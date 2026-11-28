//! Logos: bounded operator-declared research ancestry, never a verification engine.
use crate::Result;
use serde::{Deserialize,Serialize};
use std::{fs::OpenOptions,io::Write,path::Path};
const MAX_FILE:usize=512*1024;
const MAX_REVISIONS:usize=36;
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Relation{Supports,Contradicts,Ambiguous}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Confidence{Undecided,Low,Moderate,High}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation{
    pub relation:Relation,pub description:String,pub source_ref:String,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft{
    pub hypothesis:String,pub alternative:String,pub prediction:String,pub falsifier:String,
    pub method:String,pub confidence:Confidence,pub rationale:String,
    pub observation:Option<Observation>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision{pub id:usize,pub parent:Option<usize>,pub draft:Draft}
#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dossier{
    schema:String,authority:String,status:String,revisions:Vec<Revision>,
}
fn field(s:&str,max:usize)->Result<()>{
    if s.trim().is_empty()||s.len()>max||s.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\t')){
        return Err("required research field empty, oversized or contains control characters".into());
    }Ok(())
}
impl Draft{
    fn validate(&self)->Result<()>{
        for s in [&self.hypothesis,&self.alternative,&self.prediction,&self.falsifier,&self.method,&self.rationale]{field(s,2048)?;}
        if self.hypothesis.trim()==self.alternative.trim(){return Err("alternative must differ from hypothesis".into());}
        if let Some(o)=&self.observation{field(&o.description,2048)?;field(&o.source_ref,1024)?;}
        Ok(())
    }
}
impl Dossier{
    pub fn start(draft:Draft)->Result<Self>{
        let d=Self{schema:"phipsyche/logos-dossier/v1".into(),authority:"none".into(),status:"operator_declared_unverified".into(),revisions:vec![Revision{id:1,parent:None,draft}]};
        d.validate()?;Ok(d)
    }
    fn validate(&self)->Result<()>{
        if self.schema!="phipsyche/logos-dossier/v1"||self.authority!="none"||self.status!="operator_declared_unverified"||
            self.revisions.is_empty()||self.revisions.len()>MAX_REVISIONS{return Err("invalid dossier envelope".into());}
        for (i,r) in self.revisions.iter().enumerate(){
            if r.id!=i+1||if i==0{r.parent.is_some()}else{!matches!(r.parent,Some(p) if p>0&&p<r.id)}{
                return Err("invalid research ancestry".into());
            }
            r.draft.validate()?;
        }
        if serde_json::to_vec(self)?.len()>MAX_FILE{return Err("dossier exceeds 512 KiB".into());}Ok(())
    }
    pub fn parse(bytes:&[u8])->Result<Self>{
        if bytes.len()>MAX_FILE{return Err("dossier exceeds 512 KiB".into());}
        let d:Self=serde_json::from_slice(bytes)?;d.validate()?;Ok(d)
    }
    pub fn append(&mut self,parent:usize,draft:Draft)->Result<()>{
        if parent==0||parent>self.revisions.len()||self.revisions.len()>=MAX_REVISIONS{return Err("invalid parent or revision limit reached".into());}
        draft.validate()?;
        self.revisions.push(Revision{id:self.revisions.len()+1,parent:Some(parent),draft});
        if let Err(e)=self.validate(){self.revisions.pop();return Err(e);}
        Ok(())
    }
    pub fn revisions(&self)->&[Revision]{&self.revisions}
    pub fn save(&self,path:&Path)->Result<()>{
        self.validate()?;
        let mut opts=OpenOptions::new();opts.write(true).create_new(true);
        #[cfg(unix)] {use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
        let mut f=opts.open(path)?;f.write_all(&serde_json::to_vec(self)?)?;f.sync_all()?;Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn draft()->Draft{Draft{hypothesis:"Pattern A transfers".into(),alternative:"Chance explains pattern".into(),prediction:"Held-out accuracy improves".into(),falsifier:"No improvement over control".into(),method:"Compare seeded held-out trials".into(),confidence:Confidence::Undecided,rationale:"No independent result yet".into(),observation:None}}
    #[test]fn branch_preserves_prior_records(){
        let mut d=Dossier::start(draft()).unwrap();
        let mut b=draft();b.observation=Some(Observation{relation:Relation::Contradicts,description:"Control matched".into(),source_ref:"fixture:run1".into()});
        d.append(1,b).unwrap();d.append(1,draft()).unwrap();
        assert_eq!(d.revisions()[2].parent,Some(1));assert!(d.revisions()[0].draft.observation.is_none());
        assert!(matches!(d.revisions()[1].draft.observation.as_ref().unwrap().relation,Relation::Contradicts));
        assert!(d.append(4,draft()).is_err());assert_eq!(d.revisions().len(),3);
    }
    #[test]fn malformed_authority_and_ancestry_fail(){
        let d=Dossier::start(draft()).unwrap();let mut v=serde_json::to_value(d).unwrap();
        v["authority"]="approved".into();assert!(Dossier::parse(&serde_json::to_vec(&v).unwrap()).is_err());
        v["authority"]="none".into();v["revisions"][0]["parent"]=1.into();assert!(Dossier::parse(&serde_json::to_vec(&v).unwrap()).is_err());
        v["revisions"][0]["parent"]=serde_json::Value::Null;v["verified"]=true.into();assert!(Dossier::parse(&serde_json::to_vec(&v).unwrap()).is_err());
    }
    #[test]fn required_fields_and_limits(){
        let mut b=draft();b.falsifier=" ".into();assert!(Dossier::start(b).is_err());
        let mut b=draft();b.alternative=b.hypothesis.clone();assert!(Dossier::start(b).is_err());
        let mut d=Dossier::start(draft()).unwrap();for _ in 1..36{d.append(1,draft()).unwrap();}
        assert!(d.append(1,draft()).is_err());
        assert!(Dossier::parse(&vec![0;MAX_FILE+1]).is_err());
    }
    #[test]fn export_roundtrip_and_no_overwrite(){
        let p=std::env::temp_dir().join(format!("logos-{}-{}.json",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let d=Dossier::start(draft()).unwrap();d.save(&p).unwrap();
        assert_eq!(Dossier::parse(&std::fs::read(&p).unwrap()).unwrap().revisions().len(),1);
        assert!(d.save(&p).is_err());std::fs::remove_file(p).unwrap();
    }
}
