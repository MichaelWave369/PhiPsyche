use phipsyche::{mnemosyne::{inspect, read_local, EnterPlan}, Result, safe_display};
use std::path::Path;

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, path] if cmd=="inspect" => {
            let metadata=inspect(Path::new(path))?;
            println!("{}", serde_json::to_string_pretty(&metadata)?);
            eprintln!("HELD: metadata only; no authentication, ingestion or permission granted.");
        }
        [cmd, blob, reason, note, source, out] if cmd=="plan" => {
            let body=String::from_utf8(read_local(Path::new(note),16384)?)?;
            EnterPlan::new(blob,reason,&body,source)?.save(Path::new(out))?;
            eprintln!("HELD: plaintext ENTER proposal saved. Review separately with PhiMemory9 plan-review; no approval or mutation performed.");
        }
        _ => return Err("usage: mnemosyne inspect EXPORT.json | plan BLOB_ID REASON NOTE.txt SOURCE_REF OUTPUT.json".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e)=run() { eprintln!("{}",safe_display(&e.to_string())); std::process::exit(1); }
}
