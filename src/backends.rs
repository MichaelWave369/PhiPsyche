//! Optional local llama.cpp chat provider; no subprocess or model downloads.
use crate::{Inference, Ollama, Result, MAX_RESPONSE, streaming::RunControl};
use serde::Deserialize;
use std::{io::{BufRead, BufReader, Read}, time::Duration};

const ENDPOINT: &str = "http://127.0.0.1:8080/v1/chat/completions";
const MAX_FRAME: usize = 256 * 1024;
const MAX_WIRE: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Provider {
    #[default]
    Ollama,
    LlamaCpp,
}
pub enum Backend {
    Ollama(Ollama),
    LlamaCpp(LlamaCpp),
}
impl Backend {
    pub fn new(provider: Provider, model: &str) -> Result<Self> {
        match provider {
            Provider::Ollama => Ok(Self::Ollama(Ollama::new(model.to_owned())?)),
            Provider::LlamaCpp => Ok(Self::LlamaCpp(LlamaCpp::new(model)?)),
        }
    }
    pub fn label(provider: Provider, model: &str) -> String {
        format!("{} · {model}", match provider { Provider::Ollama=>"Ollama", Provider::LlamaCpp=>"llama.cpp" })
    }
}
impl Inference for Backend {
    fn complete(&self, system:&str,input:&str)->Result<String>{
        match self {Self::Ollama(b)=>b.complete(system,input),Self::LlamaCpp(b)=>b.complete(system,input)}
    }
    fn complete_stream(&self,system:&str,input:&str,control:&RunControl,emit:&mut dyn FnMut(&str)->Result<()>)->Result<String>{
        match self {Self::Ollama(b)=>b.complete_stream(system,input,control,emit),Self::LlamaCpp(b)=>b.complete_stream(system,input,control,emit)}
    }
}
pub struct LlamaCpp {
    client: reqwest::blocking::Client,
    model: String,
}
impl LlamaCpp {
    pub fn new(model:&str)->Result<Self>{
        if model.trim().is_empty() || model.len()>200 || model.chars().any(char::is_control) {
            return Err("invalid local model alias".into());
        }
        let client=reqwest::blocking::Client::builder().no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5)).timeout(Duration::from_secs(180)).build()?;
        Ok(Self{client,model:model.to_owned()})
    }
    fn request(&self,system:&str,input:&str)->serde_json::Value{
        serde_json::json!({"model":self.model,"messages":[{"role":"system","content":system},{"role":"user","content":input}],
            "stream":true,"max_tokens":768,"n":1})
    }
}
impl Inference for LlamaCpp {
    fn complete(&self,system:&str,input:&str)->Result<String>{
        self.complete_stream(system,input,&RunControl::default(),&mut |_|Ok(()))
    }
    fn complete_stream(&self,system:&str,input:&str,control:&RunControl,emit:&mut dyn FnMut(&str)->Result<()>)->Result<String>{
        control.check()?;
        let response=self.client.post(ENDPOINT).json(&self.request(system,input)).send()?.error_for_status()?;
        read_sse(BufReader::new(response),control,emit)
    }
}
#[derive(Deserialize)]
struct Chunk {
    #[serde(default)] choices: Vec<Choice>,
    error: Option<serde_json::Value>,
}
#[derive(Deserialize)]
struct Choice {
    index: usize,
    delta: Delta,
    finish_reason: Option<String>,
}
#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
    tool_calls: Option<serde_json::Value>,
    function_call: Option<serde_json::Value>,
}

// Accept standard single-line JSON SSE and multi-line data events; comments and
// usage-only frames are ignored. Require a supported finish reason and [DONE].
fn read_sse(mut reader:impl BufRead,control:&RunControl,emit:&mut dyn FnMut(&str)->Result<()>)->Result<String>{
    let mut output=String::new();
    let mut event=String::new();
    let mut total=0usize;
    let mut finished=false;
    loop{
        control.check()?;
        let mut bytes=Vec::new();
        let n=(&mut reader).take((MAX_FRAME+1) as u64).read_until(b'\n',&mut bytes)?;
        control.check()?;
        if n==0{return Err("SSE ended before completion".into());}
        total+=n;
        if n>MAX_FRAME || total>MAX_WIRE{return Err("SSE wire limit exceeded".into());}
        let line=std::str::from_utf8(&bytes)?.trim_end_matches(&['\r','\n'][..]);
        if let Some(data)=line.strip_prefix("data:"){
            let data=data.strip_prefix(' ').unwrap_or(data);
            if event.len()+data.len()+1>MAX_FRAME{return Err("SSE event limit exceeded".into());}
            if !event.is_empty(){event.push('\n');}
            event.push_str(data);
            continue;
        }
        if !line.is_empty() || event.is_empty(){continue;}
        if event=="[DONE]"{
            if !finished || output.trim().is_empty(){return Err("incomplete or empty SSE response".into());}
            return Ok(output);
        }
        let chunk:Chunk=serde_json::from_str(&event)?;
        event.clear();
        if chunk.error.is_some(){return Err("local server reported stream error".into());}
        if chunk.choices.is_empty(){continue;}
        if chunk.choices.len()!=1 || finished{return Err("unexpected SSE choice".into());}
        let choice=chunk.choices.into_iter().next().ok_or("missing choice")?;
        if choice.index!=0 || choice.delta.tool_calls.is_some() || choice.delta.function_call.is_some(){
            return Err("unsupported choice or tool call".into());
        }
        if let Some(content)=choice.delta.content{
            if output.len()+content.len()>MAX_RESPONSE{return Err("response limit exceeded".into());}
            if !content.is_empty(){emit(&content)?;output.push_str(&content);}
        }
        if let Some(reason)=choice.finish_reason{
            if reason!="stop" && reason!="length"{return Err("unsupported finish reason".into());}
            finished=true;
        }
        control.check()?;
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use std::io::Cursor;
    const GOOD:&str=concat!(": ping\r\n\r\n","data: {\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\"}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"hello \"}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"world\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: {\"choices\":[],\"usage\":{}}\n\n","data: [DONE]\n\n");
    #[test]
    fn actual_deltas_and_finish(){
        let mut deltas=vec![];
        let result=read_sse(Cursor::new(GOOD),&RunControl::default(),&mut |s|{deltas.push(s.to_owned());Ok(())}).unwrap();
        assert_eq!(result,"hello world");assert_eq!(deltas,["hello ","world"]);
    }
    #[test]
    fn rejects_incomplete_invalid_and_tool_streams(){
        for raw in ["data: [DONE]\n\n","data: invalid\n\n","data: {\"error\":{}}\n\n",
            "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[]}}]}\n\n",
            GOOD.trim_end_matches("data: [DONE]\n\n")]{
            assert!(read_sse(Cursor::new(raw),&RunControl::default(),&mut |_|Ok(())).is_err());
        }
        assert!(read_sse(Cursor::new(vec![b'x';MAX_FRAME+1]),&RunControl::default(),&mut |_|Ok(())).is_err());
    }
    #[test]
    fn cancellation_and_callback_errors(){
        let c=RunControl::default();
        assert!(read_sse(Cursor::new(GOOD),&c,&mut |_|{c.cancel();Ok(())}).is_err());
        assert!(read_sse(Cursor::new(GOOD),&RunControl::default(),&mut |_|Err("channel closed".into())).is_err());
    }
    #[test]
    fn request_roles_and_fixed_endpoint(){
        let b=LlamaCpp::new("local-model").unwrap();
        let r=b.request("grounding","input");
        assert_eq!(r["messages"][0]["role"],"system");
        assert_eq!(r["messages"][1]["content"],"input");
        assert_eq!(r["stream"],true);
        assert_eq!(ENDPOINT,"http://127.0.0.1:8080/v1/chat/completions");
        assert!(LlamaCpp::new("").is_err());
    }
}
