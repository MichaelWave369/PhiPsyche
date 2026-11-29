//! Bounded Ollama NDJSON streaming and transactional publication.
use crate::{Inference, Journal, Mode, Psyche, Reflection, Result, MAX_RESPONSE};
use serde::{Deserialize, Serialize};
use std::{cell::{Cell, RefCell}, io::{BufRead, Read}, sync::atomic::{AtomicU8, Ordering}};

const MAX_FRAME: usize = 256 * 1024;
const MAX_WIRE: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub struct RunControl(AtomicU8);
impl RunControl {
    pub fn cancel(&self) -> bool {
        self.0.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire).is_ok()
    }
    pub fn check(&self) -> Result<()> {
        if self.0.load(Ordering::Acquire) != 0 { return Err("generation cancelled or closed".into()); }
        Ok(())
    }
    fn finish(&self) -> Result<()> {
        self.0.compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ()).map_err(|_| "generation cancelled or closed".into())
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Stage { mode: Mode },
    Delta { mode: Mode, text: String },
}

#[derive(Deserialize)]
struct Frame {
    #[serde(default)] response: String,
    #[serde(default)] done: bool,
    #[serde(default)] thinking: String,
    done_reason: Option<String>,
    error: Option<String>,
}
fn empty_answer(saw_thinking: bool, reason: Option<&str>) -> crate::Result<String> {
    if saw_thinking {
        return Err("Ollama returned thinking without an answer; ensure the local provider supports think:false or select a non-thinking model".into());
    }
    if reason == Some("length") {
        return Err("Ollama reached its generation limit without answer text".into());
    }
    Err("Ollama completed without answer text; check the model in Diagnostics".into())
}
pub(crate) fn read_reply(bytes: &[u8]) -> Result<String> {
    let frame: Frame = serde_json::from_slice(bytes)?;
    if frame.error.is_some() { return Err("Ollama reported a response error".into()); }
    if !frame.done { return Err("incomplete Ollama response".into()); }
    if frame.response.len() > MAX_RESPONSE { return Err("response limit exceeded".into()); }
    if frame.response.trim().is_empty() {
        return empty_answer(!frame.thinking.is_empty(), frame.done_reason.as_deref());
    }
    Ok(frame.response)
}
pub fn read_stream(mut reader: impl BufRead, control: &RunControl,
    emit: &mut dyn FnMut(&str) -> Result<()>) -> Result<String> {
    let mut output = String::new();
    let mut total = 0usize;
    let mut saw_thinking = false;
    loop {
        control.check()?;
        let mut bytes = Vec::new();
        let n = (&mut reader).take((MAX_FRAME + 1) as u64).read_until(b'\n', &mut bytes)?;
        control.check()?;
        if n == 0 { return Err("stream ended before completion".into()); }
        total += n;
        if n > MAX_FRAME || total > MAX_WIRE { return Err("stream limit exceeded".into()); }
        let frame: Frame = serde_json::from_slice(&bytes)?;
        if frame.error.is_some() { return Err("Ollama reported a stream error".into()); }
        // Never emit or retain provider thinking as a completed answer.
        saw_thinking |= !frame.thinking.is_empty();
        if output.len() + frame.response.len() > MAX_RESPONSE { return Err("response limit exceeded".into()); }
        if !frame.response.is_empty() {
            emit(&frame.response)?;
            output.push_str(&frame.response);
        }
        control.check()?;
        if frame.done {
            if output.trim().is_empty() { return empty_answer(saw_thinking, frame.done_reason.as_deref()); }
            return Ok(output);
        }
    }
}

struct Adapter<'a, I> {
    backend: &'a I,
    control: &'a RunControl,
    stages: &'a [Mode],
    next: Cell<usize>,
    emit: RefCell<&'a mut dyn FnMut(Event) -> Result<()>>,
}
impl<I: Inference> Inference for Adapter<'_, I> {
    fn complete(&self, system: &str, input: &str) -> Result<String> {
        self.control.check()?;
        let i = self.next.get();
        let mode = *self.stages.get(i).ok_or("unexpected generation stage")?;
        self.next.set(i + 1);
        (self.emit.borrow_mut())(Event::Stage { mode })?;
        self.backend.complete_stream(system, input, self.control, &mut |text| {
            self.control.check()?;
            (self.emit.borrow_mut())(Event::Delta { mode, text: text.to_owned() })
        }).map_err(|e| format!("{mode:?} stage: {e}").into())
    }
}

impl<I: Inference> Psyche<I> {
    pub fn reflect_stream(&mut self, mode: Mode, input: &str, control: &RunControl,
        emit: &mut dyn FnMut(Event) -> Result<()>) -> Result<Reflection> {
        let council = [Mode::Depth, Mode::Flow, Mode::Novelty, Mode::Council];
        let single = [mode];
        let stages: &[Mode] = if mode == Mode::Council { &council } else { &single };
        let (record, history) = {
            let adapter = Adapter { backend: &self.backend, control, stages, next: Cell::new(0), emit: RefCell::new(emit) };
            let mut staged = Psyche { backend: adapter, history: self.history.clone() };
            let record = staged.reflect(mode, input)?;
            (record, staged.history)
        };
        control.finish()?;
        self.history = history;
        Ok(record)
    }
    pub fn dream_memory_stream(&self, journal: &Journal, ids: &str, seed: &str, control: &RunControl,
        emit: &mut dyn FnMut(Event) -> Result<()>) -> Result<Reflection> {
        let adapter = Adapter { backend: &self.backend, control, stages: &[Mode::Dream], next: Cell::new(0), emit: RefCell::new(emit) };
        let staged = Psyche::new(adapter);
        let record = staged.dream_with_memory(journal, ids, seed)?;
        control.finish()?;
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[test]
    fn reads_actual_deltas_and_done() {
        let wire = b"{\"response\":\"one \",\"done\":false}\n{\"response\":\"two\",\"done\":true}\n";
        let mut chunks = Vec::new();
        let result = read_stream(Cursor::new(wire), &RunControl::default(), &mut |s| { chunks.push(s.to_owned()); Ok(()) }).unwrap();
        assert_eq!(result, "one two");
        assert_eq!(chunks, ["one ", "two"]);
    }
    #[test]
    fn incomplete_malformed_error_and_oversized_streams_fail() {
        for wire in ["{\"response\":\"partial\"}\n", "bad\n", "{\"error\":\"failure\"}\n", "{\"done\":true}\n"] {
            assert!(read_stream(Cursor::new(wire), &RunControl::default(), &mut |_| Ok(())).is_err());
        }
        assert!(read_stream(Cursor::new(vec![b'x'; MAX_FRAME+1]), &RunControl::default(), &mut |_| Ok(())).is_err());
    }
    #[test]
    fn thinking_only_completion_is_not_an_answer() {
        let wire = concat!("{\"thinking\":\"private trace\",\"response\":\"\",\"done\":false}\n",
            "{\"response\":\"\",\"done\":true,\"done_reason\":\"length\"}\n");
        let mut chunks=Vec::new();
        let err=read_stream(Cursor::new(wire),&RunControl::default(),&mut |s|{chunks.push(s.to_owned());Ok(())}).unwrap_err();
        assert!(err.to_string().contains("thinking without an answer"));
        assert!(chunks.is_empty());
        assert!(!err.to_string().contains("private trace"));
        let err=read_reply(br#"{"thinking":"private trace","response":"","done":true,"done_reason":"length"}"#).unwrap_err();
        assert!(err.to_string().contains("thinking without an answer"));
    }
    #[test]
    fn thinking_is_ignored_when_a_real_answer_arrives() {
        let wire=concat!("{\"thinking\":\"private trace\",\"response\":\"\",\"done\":false}\n",
            "{\"response\":\"Visible answer\",\"done\":true,\"done_reason\":\"stop\"}\n");
        let mut chunks=Vec::new();
        assert_eq!(read_stream(Cursor::new(wire),&RunControl::default(),&mut |s|{chunks.push(s.to_owned());Ok(())}).unwrap(),"Visible answer");
        assert_eq!(chunks,["Visible answer"]);
        assert_eq!(read_reply(br#"{"thinking":"private trace","response":"Visible answer","done":true}"#).unwrap(),"Visible answer");
        assert!(read_reply(br#"{"response":"","done":true,"done_reason":"length"}"#).unwrap_err().to_string().contains("generation limit"));
        assert!(read_reply(br#"{"response":"partial","done":false}"#).is_err());
    }
    #[test]
    fn cancellation_during_delta_stops_publication() {
        let control = RunControl::default();
        let wire = b"{\"response\":\"partial\",\"done\":true}\n";
        assert!(read_stream(Cursor::new(wire), &control, &mut |_| { control.cancel(); Ok(()) }).is_err());
        assert!(control.finish().is_err());
    }
    struct Mock;
    impl Inference for Mock {
        fn complete(&self, _: &str, _: &str) -> Result<String> { Ok("draft".into()) }
    }
    #[test]
    fn council_stages_and_commit_gate() {
        let mut p = Psyche::new(Mock);
        let mut stages = Vec::new();
        let control = RunControl::default();
        p.reflect_stream(Mode::Council, "freedom", &control, &mut |e| {
            if let Event::Stage { mode } = e { stages.push(mode); }
            Ok(())
        }).unwrap();
        assert_eq!(stages, [Mode::Depth, Mode::Flow, Mode::Novelty, Mode::Council]);
        assert_eq!(p.history().len(), 1);
        assert!(!control.cancel());
        let cancelled = RunControl::default();
        assert!(p.reflect_stream(Mode::Council, "discard", &cancelled, &mut |e| {
            if let Event::Delta { mode: Mode::Flow, .. } = e { cancelled.cancel(); }
            Ok(())
        }).is_err());
        assert_eq!(p.history().len(), 1);
        assert_eq!(p.history()[0].input, "freedom");
    }
    #[test]
    fn selected_dream_does_not_change_chat_and_event_failure_rolls_back() {
        let mut p = Psyche::new(Mock);
        p.reflect(Mode::Chat, "existing").unwrap();
        let j = Journal::from_bytes("local", br#"{"exchange":{"mode":"chat","input":"river","output":"flow"},"perspectives":[]}"#).unwrap();
        let dream = p.dream_memory_stream(&j, "1", "moon", &RunControl::default(), &mut |_| Ok(())).unwrap();
        assert_eq!(dream.sources.len(), 1);
        assert_eq!(p.history().len(), 1);
        assert!(p.reflect_stream(Mode::Chat, "fail", &RunControl::default(), &mut |_| Err("closed channel".into())).is_err());
        assert_eq!(p.history().len(), 1);
    }
}
