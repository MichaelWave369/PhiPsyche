//! Explicit file-only handoff adapter, independent of conversation and archive state.
use phipsyche::{trinity::Note,Result};
use serde::Deserialize;
use serde_json::{json,Value};
use std::path::Path;

#[derive(Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum Action{
    Prepare{content:String,source_ref:String},
    Inspect{packet:String},
    SavePacket{packet:String,path:String},
    PreviewPlan{packet:String,blob:String,reason:String},
    SavePlan{packet:String,blob:String,reason:String,path:String},
}
fn view(note:&Note)->Result<Value>{
    Ok(json!({"packet":serde_json::to_string_pretty(note)?,"buddy":note.buddy_draft()}))
}
fn destination(path:&str)->Result<&Path>{
    if path.trim().is_empty()||path.len()>4096||path.chars().any(char::is_control){return Err("invalid output path".into());}
    let p=Path::new(path);
    if !p.is_absolute(){return Err("choose an absolute new output path".into());}
    Ok(p)
}
pub fn apply(action:Action)->Result<Value>{
    match action{
        Action::Prepare{content,source_ref}=>view(&Note::new(&content,&source_ref)?),
        Action::Inspect{packet}=>view(&Note::parse(packet.as_bytes())?),
        Action::SavePacket{packet,path}=>{
            Note::parse(packet.as_bytes())?.save(destination(&path)?)?;
            Ok(json!({"saved":true}))
        }
        Action::PreviewPlan{packet,blob,reason}=>{
            let plan=Note::parse(packet.as_bytes())?.memory_plan(&blob,&reason)?;
            Ok(json!({"plan":serde_json::from_slice::<Value>(&plan.bytes()?)?,"status":"unapproved"}))
        }
        Action::SavePlan{packet,blob,reason,path}=>{
            Note::parse(packet.as_bytes())?.memory_plan(&blob,&reason)?.save(destination(&path)?)?;
            Ok(json!({"saved":true,"status":"unapproved"}))
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn packet()->String{
        apply(Action::Prepare{content:"  synthetic note  ".into(),source_ref:"operator:fixture".into()}).unwrap()["packet"].as_str().unwrap().to_owned()
    }
    #[test]
    fn preview_and_inspection_preserve_exact_note(){
        let p=packet();
        let v=apply(Action::Inspect{packet:p.clone()}).unwrap();
        assert_eq!(v["buddy"]["text"],"synthetic note");
        let plan=apply(Action::PreviewPlan{packet:p,blob:"a".repeat(32),reason:"review".into()}).unwrap();
        assert_eq!(plan["plan"]["content"],"synthetic note");assert_eq!(plan["status"],"unapproved");
    }
    #[test]
    fn invalid_packet_and_relative_path_fail(){
        let p=packet();
        let bad=p.replace("\"none\"","\"approved\"");
        assert!(apply(Action::Inspect{packet:bad}).is_err());
        assert!(apply(Action::SavePacket{packet:p,path:"relative.json".into()}).is_err());
    }
    #[test]
    fn outputs_are_new_files_and_native_compatible(){
        let dir=std::env::temp_dir().join(format!("symbiosis-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        let path=dir.join("note.json");let plan=dir.join("plan.json");
        let p=packet();
        let save=||Action::SavePacket{packet:p.clone(),path:path.to_string_lossy().into_owned()};
        apply(save()).unwrap();assert!(apply(save()).is_err());
        assert_eq!(Note::load(&path).unwrap().buddy_draft().text,"synthetic note");
        apply(Action::SavePlan{packet:p,blob:"a".repeat(32),reason:"review".into(),path:plan.to_string_lossy().into_owned()}).unwrap();
        let v:Value=serde_json::from_slice(&std::fs::read(plan).unwrap()).unwrap();
        assert_eq!(v["schema"],"phi-memory9/operator-plan-r0.4");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
