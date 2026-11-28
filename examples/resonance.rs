use phipsyche::{resonance::{benchmark,compare,LocalEmbed}, safe_display, Journal, Result};
use std::path::Path;
fn run()->Result<()> {
    let args:Vec<String>=std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd,model,threshold] if cmd=="benchmark" => {
            let backend=LocalEmbed::new(model)?;
            let result=benchmark(&backend,threshold.parse()?)?;
            println!("{}",serde_json::to_string_pretty(&result)?);
            eprintln!("Authored synthetic smoke fixture only; no held-out performance claim.");
        }
        [cmd,model,path,ids,threshold,query] if cmd=="compare-local" => {
            let journal=Journal::load(Path::new(path))?;
            let backend=LocalEmbed::new(model)?;
            let result=compare(&backend,&journal,ids,query,threshold.parse()?)?;
            println!("{}",serde_json::to_string_pretty(&result)?);
            eprintln!("Suggestions only; no memory changes. Cosine is not probability or evidence.");
        }
        _=>return Err("usage: resonance benchmark MODEL THRESHOLD | compare-local MODEL JOURNAL IDS THRESHOLD QUERY (explicitly sends selected user inputs and query to local Ollama)".into())
    }
    Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("{}",safe_display(&e.to_string()));std::process::exit(1);}}
