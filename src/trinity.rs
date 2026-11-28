//! Operator-authored offline handoff. No database, model, or execution access.
use crate::{mnemosyne::{self,EnterPlan},Result};
use serde::{Deserialize,Serialize};
use std::{fs::OpenOptions,io::Write,path::Path};
const MAX_PACKET:usize=32768;
const SCHEMA:&str="phipsyche/trinity-note/v1";

#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    schema:String,
    source_kind:String,
    authority:String,
    content:String,
    source_ref:String,
}
#[derive(Serialize)]
pub struct BuddyDraft<'a>{
    pub text:&'a str,
    pub source_ref:&'a str,
    pub status:&'static str,
}
impl Note {
    pub fn new(content:&str,source_ref:&str)->Result<Self>{
        let n=Self{schema:SCHEMA.into(),source_kind:"operator_declared_unverified".into(),
            authority:"none".into(),content:content.trim().into(),source_ref:source_ref.trim().into()};
        n.validate()?;Ok(n)
    }
    fn validate(&self)->Result<()>{
        if self.schema!=SCHEMA||self.source_kind!="operator_declared_unverified"||self.authority!="none"||
            self.content.trim()!=self.content||self.content.is_empty()||self.content.chars().count()>4096||
            self.source_ref.trim()!=self.source_ref||self.source_ref.is_empty()||self.source_ref.chars().count()>1024||
            self.content.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\t'))||
            self.source_ref.chars().any(char::is_control){
            return Err("invalid or unsupported operator note".into());
        }
        if serde_json::to_vec(self)?.len()>MAX_PACKET{return Err("note exceeds 32 KiB".into());}
        Ok(())
    }
    pub fn parse(bytes:&[u8])->Result<Self>{
        if bytes.len()>MAX_PACKET{return Err("note exceeds 32 KiB".into());}
        let n:Self=serde_json::from_slice(bytes)?;n.validate()?;Ok(n)
    }
    pub fn load(path:&Path)->Result<Self>{Self::parse(&mnemosyne::read_local(path,MAX_PACKET)?)}
    pub fn save(&self,path:&Path)->Result<()>{
        self.validate()?;
        let mut opts=OpenOptions::new();opts.write(true).create_new(true);
        #[cfg(unix)] {use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
        let mut file=opts.open(path)?;file.write_all(&serde_json::to_vec(self)?)?;file.sync_all()?;Ok(())
    }
    pub fn buddy_draft(&self)->BuddyDraft<'_>{
        BuddyDraft{text:&self.content,source_ref:&self.source_ref,status:"unapproved_manual_entry"}
    }
    pub fn memory_plan(&self,blob:&str,reason:&str)->Result<EnterPlan>{
        EnterPlan::new(blob,reason,&self.content,&self.source_ref)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn same_note_maps_to_both_native_contracts(){
        let n=Note::new("  Consider uncertainty 🌱  "," operator:review ").unwrap();
        let b=n.buddy_draft();
        assert_eq!(b.text,"Consider uncertainty 🌱");assert_eq!(b.status,"unapproved_manual_entry");
        let p=n.memory_plan(&"a".repeat(32),"review").unwrap();
        let v:serde_json::Value=serde_json::from_slice(&p.bytes().unwrap()).unwrap();
        assert_eq!(v["content"],b.text);assert_eq!(v["source_ref"],b.source_ref);
    }
    #[test]
    fn authority_and_unknown_fields_rejected(){
        let n=Note::new("note","operator").unwrap();
        let mut v=serde_json::to_value(n).unwrap();v["authority"]="approved".into();
        assert!(Note::parse(&serde_json::to_vec(&v).unwrap()).is_err());
        v["authority"]="none".into();v["verified"]=true.into();
        assert!(Note::parse(&serde_json::to_vec(&v).unwrap()).is_err());
        let raw=br#"{"schema":"phipsyche/trinity-note/v1","schema":"phipsyche/trinity-note/v1","source_kind":"operator_declared_unverified","authority":"none","content":"note","source_ref":"operator"}"#;
        assert!(Note::parse(raw).is_err());
    }
    #[test]
    fn bounds_and_control_characters(){
        assert!(Note::new(" ","operator").is_err());
        assert!(Note::new("note","").is_err());
        assert!(Note::new(&"a".repeat(4097),"operator").is_err());
        assert!(Note::new("note","x\nx").is_err());
        assert!(Note::new("a\0b","operator").is_err());
        assert!(Note::parse(&vec![0;MAX_PACKET+1]).is_err());
    }
    #[test]
    fn file_roundtrip_no_overwrite(){
        let path=std::env::temp_dir().join(format!("trinity-{}-{}.json",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let n=Note::new("note","operator").unwrap();n.save(&path).unwrap();
        assert_eq!(Note::load(&path).unwrap().buddy_draft().text,"note");
        assert!(n.save(&path).is_err());std::fs::remove_file(path).unwrap();
    }
}
