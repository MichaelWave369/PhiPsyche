//! Opt-in real-provider acceptance. Synthetic prompts only; no files or archive.
use phipsyche::{backends::{Backend,Provider}, diagnostics, streaming::{Event,RunControl}, Mode,Psyche,Result};
use serde_json::{json,Value};
use std::time::Instant;

fn require(ok:bool, why:&str)->Result<()>{
    if !ok{return Err(why.to_owned().into());} Ok(())
}
fn run()->Result<Value>{
    let args:Vec<String>=std::env::args().skip(1).collect();
    let [provider,model]=args.as_slice() else{return Err("usage: provider_acceptance ollama|llama_cpp MODEL".into());};
    let provider=match provider.as_str(){
        "ollama"=>Provider::Ollama,"llama_cpp"=>Provider::LlamaCpp,_=>return Err("unknown provider".into())
    };
    require(!model.to_ascii_lowercase().contains("cloud"),"cloud-labeled model refused")?;
    let inventory=diagnostics::inventory(provider)?;
    require(inventory.model_ids.iter().any(|id|id==model),"model not advertised")?;
    let smoke=diagnostics::smoke_with(&Backend::new(provider,model)?)?;
    // Test the non-streaming path used by lineage proposals and the CLI too.
    // Keep the existing llama.cpp receipt shape stable.
    let mut direct_ms=None;
    if matches!(provider,Provider::Ollama) {
        use phipsyche::Inference;
        let start=Instant::now();
        let answer=Backend::new(provider,model)?.complete("Synthetic acceptance. Respond in one brief sentence.","What is patience?")?;
        require(!answer.trim().is_empty(),"non-streaming answer empty")?;
        direct_ms=Some(start.elapsed().as_millis());
    }
    let mut psyche=Psyche::new(Backend::new(provider,model)?);
    let mut checks=Vec::new();
    let start=Instant::now();
    let mut stages=Vec::new();
    let mut deltas=0usize;
    let chat=psyche.reflect_stream(Mode::Chat,"In one brief sentence, reflect on patience.",&RunControl::default(),&mut |e|{
        match e{Event::Stage{mode}=>stages.push(mode),Event::Delta{text,..}=>{if !text.is_empty(){deltas+=1;}}} Ok(())
    })?;
    require(stages==[Mode::Chat]&&deltas>0&&!chat.exchange.output.trim().is_empty()&&psyche.history().len()==1,"chat contract failed")?;
    checks.push(json!({"name":"chat","elapsed_ms":start.elapsed().as_millis(),"deltas":deltas}));
    let before=serde_json::to_vec(psyche.history())?;
    let cancel=RunControl::default();
    let mut saw_delta=false;
    let mut accepted=false;
    let start=Instant::now();
    let result=psyche.reflect_stream(Mode::Chat,"Describe a fictional garden in a few words.",&cancel,&mut |e|{
        if let Event::Delta{text,..}=e{if !text.is_empty()&&!saw_delta{saw_delta=true;accepted=cancel.cancel();}}
        Ok(())
    });
    require(saw_delta&&accepted&&result.is_err()&&serde_json::to_vec(psyche.history())?==before,"cancellation did not preserve completed history")?;
    checks.push(json!({"name":"cancel_after_delta","elapsed_ms":start.elapsed().as_millis()}));
    let start=Instant::now();
    let dream=psyche.reflect_stream(Mode::Dream,"A fictional blue river.",&RunControl::default(),&mut |_|Ok(()))?;
    require(dream.exchange.mode==Mode::Dream&&!dream.exchange.output.trim().is_empty()&&serde_json::to_vec(psyche.history())?==before,"dream isolation or provider recovery failed")?;
    checks.push(json!({"name":"dream_recovery","elapsed_ms":start.elapsed().as_millis()}));
    let start=Instant::now();
    let mut stages=Vec::new();
    let council=psyche.reflect_stream(Mode::Council,"Briefly consider curiosity and uncertainty.",&RunControl::default(),&mut |e|{
        if let Event::Stage{mode}=e{stages.push(mode);} Ok(())
    })?;
    require(stages==[Mode::Depth,Mode::Flow,Mode::Novelty,Mode::Council]&&council.perspectives.len()==3&&psyche.history().len()==2&&!council.exchange.output.trim().is_empty(),"council contract failed")?;
    checks.push(json!({"name":"council","elapsed_ms":start.elapsed().as_millis(),"stages":stages}));
    Ok(json!({"schema":"phipsyche/provider-acceptance/v1","passed":true,"provider":inventory.provider,
        "model":model,"smoke":smoke,"non_streaming_elapsed_ms":direct_ms,"checks":checks,"scope":"synthetic prompts; structural acceptance only; not semantic quality or GPU measurement"}))
}
fn main(){
    match run(){Ok(report)=>println!("{}",serde_json::to_string_pretty(&report).expect("serialize receipt")),
        Err(e)=>{eprintln!("{}",phipsyche::safe_display(&e.to_string()));std::process::exit(1);}}
}
