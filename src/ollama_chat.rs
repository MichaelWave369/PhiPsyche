//! Native Ollama chat protocol. Separate thinking is discarded; answer publication
//! waits for a bounded, complete reply so recognizable leaked think tags cannot
//! become visible or enter history. Unmarked reasoning cannot be reliably detected.
use crate::{streaming::RunControl,Result,MAX_RESPONSE};
use serde::Deserialize;
use std::io::{BufRead,Read};
pub(crate) const MAX_WIRE:usize=4*1024*1024;
const MAX_FRAME:usize=256*1024;

#[derive(Deserialize)]
struct Message {
    role:String,
    #[serde(default)] content:String,
    thinking:Option<String>,
    tool_calls:Option<Vec<serde_json::Value>>,
}
#[derive(Deserialize)]
struct Frame {
    message:Option<Message>,
    #[serde(default)] done:bool,
    done_reason:Option<String>,
    error:Option<String>,
}
#[derive(Default)]
struct Answer { text:String, saw_thinking:bool }
impl Answer {
    fn add(&mut self,frame:&Frame)->Result<()>{
        if frame.error.is_some(){return Err("Ollama reported a chat error".into());}
        if let Some(m)=&frame.message{
            if m.role!="assistant"||m.tool_calls.as_ref().is_some_and(|v|!v.is_empty()){
                return Err("unexpected Ollama chat role or tool call".into());
            }
            self.saw_thinking|=m.thinking.as_ref().is_some_and(|s|!s.is_empty());
            if self.text.len()+m.content.len()>MAX_RESPONSE{return Err("response limit exceeded".into());}
            self.text.push_str(&m.content);
        }else if !frame.done{
            return Err("missing Ollama chat message".into());
        }
        Ok(())
    }
    fn finish(self,reason:Option<&str>)->Result<String>{
        if self.text.trim().is_empty(){
            if self.saw_thinking{return Err("Ollama returned thinking without an answer; try an installed non-thinking model or update Ollama".into());}
            if reason==Some("length"){return Err("Ollama exhausted its generation budget without answer text".into());}
            return Err("Ollama completed without answer text; check Diagnostics".into());
        }
        // Reject rather than guessing which portions of leaked text were intended as an answer.
        let lowered=self.text.to_ascii_lowercase();
        if lowered.contains("<think>")||lowered.contains("</think>"){
            return Err("Ollama returned raw thinking markup in answer content; try an installed non-thinking model or update Ollama".into());
        }
        Ok(self.text)
    }
}
pub(crate) fn read_reply(bytes:&[u8])->Result<String>{
    if bytes.len()>MAX_WIRE{return Err("chat response limit exceeded".into());}
    let frame:Frame=serde_json::from_slice(bytes)?;
    let mut a=Answer::default();a.add(&frame)?;
    if !frame.done{return Err("incomplete Ollama chat response".into());}
    a.finish(frame.done_reason.as_deref())
}
pub(crate) fn read_stream(mut reader:impl BufRead,control:&RunControl,emit:&mut dyn FnMut(&str)->Result<()>)->Result<String>{
    let mut a=Answer::default();let mut total=0usize;
    loop{
        control.check()?;
        let mut bytes=Vec::new();
        let n=(&mut reader).take((MAX_FRAME+1) as u64).read_until(b'\n',&mut bytes)?;
        control.check()?;
        if n==0{return Err("chat stream ended before completion".into());}
        total+=n;
        if n>MAX_FRAME||total>MAX_WIRE{return Err("chat stream limit exceeded".into());}
        let frame:Frame=serde_json::from_slice(&bytes)?;
        a.add(&frame)?;
        if frame.done{
            let answer=a.finish(frame.done_reason.as_deref())?;
            control.check()?;emit(&answer)?;control.check()?;
            return Ok(answer);
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::{io::{Cursor,Write},net::TcpListener,time::Duration};
    #[test]fn separate_thinking_and_answer(){
        let wire=concat!("{\"message\":{\"role\":\"assistant\",\"thinking\":\"private trace\",\"content\":\"\"},\"done\":false}\n",
            "{\"message\":{\"role\":\"assistant\",\"content\":\"Visible \"},\"done\":false}\n",
            "{\"message\":{\"role\":\"assistant\",\"content\":\"answer\"},\"done\":true,\"done_reason\":\"stop\"}\n");
        let mut chunks=Vec::new();
        let result=read_stream(Cursor::new(wire),&RunControl::default(),&mut |s|{chunks.push(s.to_owned());Ok(())}).unwrap();
        assert_eq!(result,"Visible answer");assert_eq!(chunks,["Visible answer"]);
        assert_eq!(read_reply(br#"{"message":{"role":"assistant","thinking":"private","content":"Visible answer"},"done":true}"#).unwrap(),result);
    }
    #[test]fn reject_wrapped_or_unmatched_thinking_even_across_frames(){
        for wire in [
            concat!("{\"message\":{\"role\":\"assistant\",\"content\":\"raw private reasoning </th\"}}\n","{\"message\":{\"role\":\"assistant\",\"content\":\"ink> answer\"},\"done\":true}\n"),
            "{\"message\":{\"role\":\"assistant\",\"content\":\"<think>raw</think> answer\"},\"done\":true}\n"
        ]{
            let mut called=false;
            let e=read_stream(Cursor::new(wire),&RunControl::default(),&mut |_|{called=true;Ok(())}).unwrap_err();
            assert!(!called);assert!(e.to_string().contains("raw thinking markup"));assert!(!e.to_string().contains("private reasoning"));
        }
        assert!(read_reply(br#"{"message":{"role":"assistant","content":"trace </think> answer"},"done":true}"#).is_err());
    }
    #[test]fn invalid_incomplete_and_thinking_only_fail_closed(){
        for wire in [
            "{\"message\":{\"role\":\"assistant\",\"thinking\":\"trace\"},\"done\":true,\"done_reason\":\"length\"}\n",
            "{\"message\":{\"role\":\"assistant\",\"content\":\"partial\"}}\n",
            "{\"message\":{\"role\":\"user\",\"content\":\"not an answer\"},\"done\":true}\n",
            "{\"message\":{\"role\":\"assistant\",\"content\":\"answer\",\"tool_calls\":[{}]},\"done\":true}\n",
            "{\"response\":\"legacy\",\"done\":true}\n",
            "{\"error\":\"failure\"}\n"
        ]{assert!(read_stream(Cursor::new(wire),&RunControl::default(),&mut |_|panic!("invalid stream emitted")).is_err());}
        assert!(read_stream(Cursor::new(vec![b'x';MAX_FRAME+1]),&RunControl::default(),&mut |_|Ok(())).is_err());
    }
    #[test]fn cancelled_or_callback_failure_prevents_completion(){
        let wire=br#"{"message":{"role":"assistant","content":"answer"},"done":true}"#;
        let c=RunControl::default();c.cancel();
        assert!(read_stream(Cursor::new(wire),&c,&mut |_|panic!("cancelled")).is_err());
        let c=RunControl::default();
        assert!(read_stream(Cursor::new(wire),&c,&mut |_|{c.cancel();Ok(())}).is_err());
        assert!(read_stream(Cursor::new(wire),&RunControl::default(),&mut |_|Err("callback failed".into())).is_err());
    }
    #[test]fn native_http_chat_contract_both_modes(){
        for stream in [true,false]{
            let listener=TcpListener::bind("127.0.0.1:0").unwrap();
            let url=format!("http://{}/api/chat",listener.local_addr().unwrap());
            let server=std::thread::spawn(move||{
                let (mut socket,_)=listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut reader=std::io::BufReader::new(&mut socket);
                let mut first=String::new();reader.read_line(&mut first).unwrap();
                assert!(first.starts_with("POST /api/chat "));
                let mut len=None;
                loop{
                    let mut line=String::new();assert!(reader.read_line(&mut line).unwrap()>0);
                    if line=="\r\n"{break;}
                    if let Some((key,val))=line.split_once(':'){if key.eq_ignore_ascii_case("content-length"){len=Some(val.trim().parse::<usize>().unwrap());}}
                }
                let mut body=vec![0;len.unwrap()];reader.read_exact(&mut body).unwrap();drop(reader);
                let v:serde_json::Value=serde_json::from_slice(&body).unwrap();
                assert_eq!(v["think"],false);assert_eq!(v["stream"],stream);
                assert_eq!(v["messages"][0]["role"],"system");assert_eq!(v["messages"][1]["content"],"fixture");
                let body=if stream{"{\"message\":{\"role\":\"assistant\",\"thinking\":\"trace\"},\"done\":false}\n{\"message\":{\"role\":\"assistant\",\"content\":\"answer\"},\"done\":true}\n"}
                    else{"{\"message\":{\"role\":\"assistant\",\"thinking\":\"trace\",\"content\":\"answer\"},\"done\":true}"};
                write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",if stream{"application/x-ndjson"}else{"application/json"},body.len(),body).unwrap();
            });
            let provider=crate::Ollama::new("qwen3:4b".into()).unwrap();
            let mut chunks=Vec::new();
            let result=provider.chat_at(&url,"system","fixture",stream,&RunControl::default(),&mut |s|{chunks.push(s.to_owned());Ok(())});
            server.join().unwrap();assert_eq!(result.unwrap(),"answer");
            if stream{assert_eq!(chunks,["answer"]);}else{assert!(chunks.is_empty());}
        }
    }
}
