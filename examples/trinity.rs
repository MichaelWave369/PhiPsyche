use phipsyche::{mnemosyne,trinity::Note,Result,safe_display};
use std::path::Path;
fn run()->Result<()>{
    let args:Vec<String>=std::env::args().skip(1).collect();
    match args.as_slice(){
        [cmd,note,source,out] if cmd=="prepare"=>{
            let text=String::from_utf8(mnemosyne::read_local(Path::new(note),32768)?)?;
            Note::new(&text,source)?.save(Path::new(out))?;
        }
        [cmd,path] if cmd=="inspect"=>{
            println!("{}",serde_json::to_string_pretty(&Note::load(Path::new(path))?)?);
        }
        [cmd,path] if cmd=="buddy-draft"=>{
            let note=Note::load(Path::new(path))?;
            println!("{}",serde_json::to_string_pretty(&note.buddy_draft())?);
        }
        [cmd,path,blob,reason,out] if cmd=="memory-plan"=>{
            Note::load(Path::new(path))?.memory_plan(blob,reason)?.save(Path::new(out))?;
        }
        _=>return Err("usage: trinity prepare NOTE.txt SOURCE_REF OUT.json | inspect PACKET | buddy-draft PACKET | memory-plan PACKET BLOB_ID REASON OUT.json".into())
    }
    Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("{}",safe_display(&e.to_string()));std::process::exit(1);}}
