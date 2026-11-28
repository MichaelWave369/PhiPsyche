use phipsyche::{logos::{Dossier,Draft},Result};
use serde::Deserialize;
use serde_json::{json,Value};
use std::path::Path;
#[derive(Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum Action{
    Start{draft:Draft},Append{packet:String,parent:usize,draft:Draft},Inspect{packet:String},Save{packet:String,path:String},
}
fn view(d:&Dossier)->Result<Value>{Ok(json!({"packet":serde_json::to_string(d)?,"revisions":d.revisions(),"status":"operator_declared_unverified"}))}
pub fn apply(a:Action)->Result<Value>{
    match a{
        Action::Start{draft}=>view(&Dossier::start(draft)?),
        Action::Append{packet,parent,draft}=>{let mut d=Dossier::parse(packet.as_bytes())?;d.append(parent,draft)?;view(&d)}
        Action::Inspect{packet}=>view(&Dossier::parse(packet.as_bytes())?),
        Action::Save{packet,path}=>{
            let p=Path::new(&path);
            if !p.is_absolute()||path.len()>4096||path.chars().any(char::is_control){return Err("choose an absolute new output path".into());}
            Dossier::parse(packet.as_bytes())?.save(p)?;Ok(json!({"saved":true}))
        }
    }
}
