//! Read-only semantic comparisons with explicitly scoped, inspectable sources.
use crate::archive::Store;
use phipsyche::{resonance::{self, Embed}, Journal, Mode, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Discovery {
    Journal { ids: String },
    Sessions { ids: String },
}

#[derive(Deserialize)]
pub struct Request {
    pub scope: Discovery,
    pub model: String,
    pub query: String,
    pub threshold: f64,
}

pub fn journal_compare<E: Embed>(backend: &E, journal: &Journal, ids: &str, query: &str, threshold: f64) -> Result<Value> {
    let result=resonance::compare(backend,journal,ids,query,threshold)?;
    let sources=result.scope.iter().map(|id| {
        let (_,r)=journal.entries().find(|(n,_)|n==id).ok_or("line not found")?;
        Ok(json!({"line":id,"kind":"journal","input":r.exchange.input}))
    }).collect::<Result<Vec<_>>>()?;
    Ok(json!({"comparison":result,"sources":sources}))
}

fn session_ids(ids: &str) -> Result<Vec<i64>> {
    let mut seen=BTreeSet::new();
    let mut out=Vec::new();
    for token in ids.split(',') {
        let id=token.trim().parse::<i64>()?;
        if id<=0 || out.len()>=5 || !seen.insert(id) { return Err("select 1–5 unique positive snapshot IDs".into()); }
        out.push(id);
    }
    if out.is_empty(){return Err("select snapshot IDs".into());}
    Ok(out)
}

pub fn session_compare<E: Embed>(backend: &E, store: &Store, ids: &str, query: &str, threshold: f64) -> Result<Value> {
    let ids=session_ids(ids)?;
    let mut rows=Vec::new();
    let mut sources=Vec::new();
    // All snapshots must validate before a provider call. Only user input is copied.
    for id in ids {
        for (index,e) in store.open_session(id)?.into_iter().enumerate() {
            if e.mode==Mode::Dream { return Err("fiction excluded".into()); }
            let line=rows.len()+1;
            rows.push(json!({"exchange":{"mode":"chat","input":e.input,"output":"excluded"},"perspectives":[]}).to_string());
            sources.push(json!({"line":line,"kind":"session","session_id":id,"exchange":index+1,"input":e.input}));
        }
    }
    let journal=Journal::from_bytes("continuum-scoped",rows.join("\n").as_bytes())?;
    let scope=(1..=rows.len()).map(|i|i.to_string()).collect::<Vec<_>>().join(",");
    let result=resonance::compare(backend,&journal,&scope,query,threshold)?;
    Ok(json!({"comparison":result,"sources":sources}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use phipsyche::{Exchange, Mode};
    use std::cell::RefCell;
    struct Mock(RefCell<Vec<String>>);
    impl Embed for Mock {
        fn embed(&self,inputs:&[&str])->Result<Vec<Vec<f64>>> {
            *self.0.borrow_mut()=inputs.iter().map(|s|s.to_string()).collect();
            Ok(vec![vec![1.,0.];inputs.len()])
        }
    }
    #[test]
    fn journal_scope_excludes_other_inputs_and_generated_text() {
        let j=Journal::from_bytes("fixture",br#"{"exchange":{"mode":"chat","input":"selected","output":"secret generated"},"perspectives":[]}
{"exchange":{"mode":"chat","input":"unselected","output":"secret"},"perspectives":[]}
{"exchange":{"mode":"dream","input":"fiction","output":"story"},"perspectives":[]}"#).unwrap();
        let m=Mock(RefCell::new(vec![]));
        let result=journal_compare(&m,&j,"1","question",0.5).unwrap();
        assert_eq!(*m.0.borrow(),vec!["question","selected"]);
        assert_eq!(result["sources"][0]["line"],1);
        assert!(journal_compare(&m,&j,"3","question",0.5).is_err());
    }
    #[test]
    fn session_scope_preserves_source_ids_and_fails_before_provider() {
        let path=std::env::temp_dir().join(format!("convergence-{}-{}.sqlite",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut s=Store::open(&path).unwrap();
        let e=|input:&str|Exchange{mode:Mode::Chat,input:input.into(),output:"generated secret".into()};
        let a=s.save_session("a","mock",None,&[e("first")]).unwrap();
        let b=s.save_session("b","mock",None,&[e("second"),e("third")]).unwrap();
        let m=Mock(RefCell::new(vec![]));
        assert!(session_compare(&m,&s,&format!("{a},999"),"query",0.5).is_err());
        assert!(m.0.borrow().is_empty());
        let result=session_compare(&m,&s,&format!("{b},{a}"),"query",0.5).unwrap();
        assert_eq!(*m.0.borrow(),vec!["query","second","third","first"]);
        assert_eq!(result["sources"][1]["session_id"],b);
        assert_eq!(result["sources"][1]["exchange"],2);
        assert_eq!(result["sources"][2]["session_id"],a);
        drop(s);std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn scope_bounds() {
        for ids in ["","0","-1","1,1","1,2,3,4,5,6"] {assert!(session_ids(ids).is_err());}
        assert_eq!(session_ids("3,1").unwrap(),vec![3,1]);
    }
}
