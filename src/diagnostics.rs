//! Explicit loopback diagnostics; no private prompt, memory access, or provider launch.
use crate::{backends::{Backend,Provider}, streaming::RunControl, Inference, Result, MAX_RESPONSE};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeSet,io::Read,time::{Duration,Instant}};

const MAX_LIST:usize=1024*1024;
const MAX_MODELS:usize=128;
const OLLAMA_LIST:&str="http://127.0.0.1:11434/api/tags";
const LLAMA_LIST:&str="http://127.0.0.1:8080/v1/models";

#[derive(Debug,Serialize)]
pub struct Inventory {
    pub provider:&'static str,
    pub endpoint:&'static str,
    pub model_ids:Vec<String>,
    pub elapsed_ms:u128,
}
#[derive(Deserialize)]
struct OllamaList {models:Vec<OllamaEntry>}
#[derive(Deserialize)]
struct OllamaEntry {name:String}
#[derive(Deserialize)]
struct LlamaList {data:Vec<LlamaEntry>}
#[derive(Deserialize)]
struct LlamaEntry {id:String}

fn endpoint(p:Provider)->(&'static str,&'static str){
    match p{Provider::Ollama=>("Ollama",OLLAMA_LIST),Provider::LlamaCpp=>("llama.cpp",LLAMA_LIST)}
}
fn parse_list(p:Provider,bytes:&[u8])->Result<Vec<String>>{
    if bytes.len()>MAX_LIST{return Err("model inventory exceeds 1 MiB".into());}
    let raw:Vec<String>=match p{
        Provider::Ollama=>serde_json::from_slice::<OllamaList>(bytes)?.models.into_iter().map(|m|m.name).collect(),
        Provider::LlamaCpp=>serde_json::from_slice::<LlamaList>(bytes)?.data.into_iter().map(|m|m.id).collect(),
    };
    if raw.len()>MAX_MODELS{return Err("model inventory exceeds 128 entries".into());}
    let mut ids=BTreeSet::new();
    for id in raw{
        if id.trim().is_empty()||id.len()>200||id.chars().any(char::is_control){
            return Err("invalid advertised model ID".into());
        }
        ids.insert(id);
    }
    Ok(ids.into_iter().collect())
}
fn fetch_list(p:Provider,url:&str)->Result<Vec<String>>{
    let client=reqwest::blocking::Client::builder().no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(3)).timeout(Duration::from_secs(8)).build()?;
    let response=client.get(url).send()?.error_for_status()?;
    if !response.status().is_success(){return Err("model list returned non-success status".into());}
    let mut bytes=Vec::new();
    response.take((MAX_LIST+1) as u64).read_to_end(&mut bytes)?;
    parse_list(p,&bytes)
}
pub fn inventory(provider:Provider)->Result<Inventory>{
    let (name,url)=endpoint(provider);
    let start=Instant::now();
    let model_ids=fetch_list(provider,url)?;
    Ok(Inventory{provider:name,endpoint:url,model_ids,elapsed_ms:start.elapsed().as_millis()})
}

#[derive(Debug,Serialize)]
pub struct Smoke {
    pub elapsed_ms:u128,
    pub first_delta_ms:u128,
    pub response_chars:usize,
    pub delta_count:usize,
    pub chars_per_second:f64,
}
const SMOKE_SYSTEM:&str="This is a synthetic connectivity test. Respond briefly in plain text.";
const SMOKE_INPUT:&str="Write one short sentence about a blue circle.";
pub fn smoke_with<I:Inference>(backend:&I)->Result<Smoke>{
    let start=Instant::now();
    let mut first=None;
    let mut count=0usize;
    let mut streamed=String::new();
    let result=backend.complete_stream(SMOKE_SYSTEM,SMOKE_INPUT,&RunControl::default(),&mut |s|{
        if !s.is_empty(){
            if streamed.len()+s.len()>MAX_RESPONSE{return Err("smoke output exceeds limit".into());}
            if first.is_none(){first=Some(start.elapsed().as_millis());}
            count+=1;
            streamed.push_str(s);
        }
        Ok(())
    })?;
    if result.trim().is_empty()||result!=streamed{return Err("empty or inconsistent diagnostic stream".into());}
    let elapsed=start.elapsed();
    let chars=result.chars().count();
    Ok(Smoke{elapsed_ms:elapsed.as_millis(),first_delta_ms:first.ok_or("no response delta")?,
        response_chars:chars,delta_count:count,chars_per_second:chars as f64/elapsed.as_secs_f64().max(0.000001)})
}
pub fn smoke(provider:Provider,model:&str)->Result<Smoke>{
    let listed=inventory(provider)?;
    if !listed.model_ids.iter().any(|id|id==model){return Err("model is not advertised by selected provider".into());}
    if model.to_ascii_lowercase().contains("cloud"){return Err("cloud-labeled model refused".into());}
    smoke_with(&Backend::new(provider,model)?)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn provider_contracts_sorted_and_deduplicated(){
        assert_eq!(parse_list(Provider::Ollama,br#"{"models":[{"name":"z"},{"name":"a"},{"name":"a"}]}"#).unwrap(),["a","z"]);
        assert_eq!(parse_list(Provider::LlamaCpp,br#"{"data":[{"id":"gguf"}]}"#).unwrap(),["gguf"]);
        assert!(parse_list(Provider::Ollama,br#"{"data":[]}"#).is_err());
        assert!(parse_list(Provider::LlamaCpp,br#"{"data":[{"id":""}]}"#).is_err());
        assert!(parse_list(Provider::LlamaCpp,&vec![0;MAX_LIST+1]).is_err());
        assert!(parse_list(Provider::Ollama,br#"{"models":[]}"#).unwrap().is_empty());
    }
    #[test]
    fn http_inventory_uses_real_loopback_fixture(){
        use std::{net::TcpListener,io::{BufRead,BufReader,Write}};
        let server=TcpListener::bind("127.0.0.1:0").unwrap();
        let address=server.local_addr().unwrap();
        let thread=std::thread::spawn(move||{
            let (mut stream,_)=server.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut request=String::new();
            let mut reader=BufReader::new(&mut stream);
            reader.read_line(&mut request).unwrap();
            assert!(request.starts_with("GET /api/tags HTTP/"));
            loop{let mut line=String::new();if reader.read_line(&mut line).unwrap()==0||line=="\r\n"{break;}}
            drop(reader);
            let body=r#"{"models":[{"name":"fixture:local"}]}"#;
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
        });
        let list=fetch_list(Provider::Ollama,&format!("http://{address}/api/tags")).unwrap();
        thread.join().unwrap();
        assert_eq!(list,["fixture:local"]);
    }
    #[test]
    fn synthetic_smoke_uses_no_user_context(){
        struct Mock;
        impl Inference for Mock{
            fn complete(&self,system:&str,input:&str)->Result<String>{
                assert_eq!(system,SMOKE_SYSTEM);assert_eq!(input,SMOKE_INPUT);
                Ok("A blue circle.".into())
            }
        }
        let s=smoke_with(&Mock).unwrap();
        assert_eq!(s.response_chars,14);assert_eq!(s.delta_count,1);
        assert!(s.chars_per_second.is_finite());
    }
    #[test]
    fn rejects_inconsistent_or_failed_stream(){
        struct Broken;
        impl Inference for Broken{
            fn complete(&self,_:&str,_:&str)->Result<String>{Err("offline".into())}
        }
        assert!(smoke_with(&Broken).is_err());
        struct Divergent;
        impl Inference for Divergent{
            fn complete(&self,_:&str,_:&str)->Result<String>{unreachable!()}
            fn complete_stream(&self,_:&str,_:&str,_:&RunControl,emit:&mut dyn FnMut(&str)->Result<()>)->Result<String>{
                emit("partial")?;Ok("different".into())
            }
        }
        assert!(smoke_with(&Divergent).is_err());
    }
}
