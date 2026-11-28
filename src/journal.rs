//! Explicit, bounded import of local plaintext reflection exports.
use crate::{excerpt, Mode, Reflection, Result, MAX_INPUT, MAX_RESPONSE};
use serde::{Deserialize, Serialize};
use std::{fs::File, io::Read, path::Path};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_RECORDS: usize = 128;
const MAX_SELECTED: usize = 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemorySource {
    pub journal: String,
    pub line: usize,
    pub mode: Mode,
    pub input_excerpt: String,
    pub output_excerpt: String,
}

pub struct Journal {
    name: String,
    records: Vec<Reflection>,
}

impl Journal {
    pub fn load(path: &Path) -> Result<Self> {
        if !std::fs::metadata(path)?.is_file() { return Err("journal must be a regular file".into()); }
        let mut bytes = Vec::new();
        File::open(path)?.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes)?;
        Self::from_bytes(&path.to_string_lossy(), &bytes)
    }

    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_BYTES { return Err("journal exceeds 8 MiB".into()); }
        let text = std::str::from_utf8(bytes)?;
        let mut records = Vec::new();
        for (i, line) in text.lines().enumerate() {
            if i >= MAX_RECORDS { return Err("journal exceeds 128 records".into()); }
            let record: Reflection = serde_json::from_str(line)
                .map_err(|e| format!("invalid journal line {}: {}", i + 1, e))?;
            let e = &record.exchange;
            if e.input.trim().is_empty() || e.input.len() > MAX_INPUT ||
                e.output.trim().is_empty() || e.output.len() > MAX_RESPONSE ||
                record.perspectives.len() > 3 ||
                record.perspectives.iter().any(|p| p.text.len() > MAX_RESPONSE) ||
                record.sources.len() > MAX_SELECTED {
                return Err(format!("invalid record bounds at line {}", i + 1).into());
            }
            records.push(record);
        }
        if records.is_empty() { return Err("journal is empty".into()); }
        Ok(Self { name: name.to_owned(), records })
    }

    pub fn entries(&self) -> impl Iterator<Item = (usize, &Reflection)> {
        self.records.iter().enumerate().map(|(i, r)| (i + 1, r))
    }

    /// Accept 1–3 unique 1-based line numbers, in the operator's stated order.
    /// Generated dreams cannot be restored or used as remembered conversations.
    pub fn select(&self, selection: &str) -> Result<Vec<(usize, &Reflection)>> {
        let mut selected = Vec::new();
        for token in selection.split(',') {
            if selected.len() == MAX_SELECTED { return Err("select at most three records".into()); }
            let id: usize = token.trim().parse()?;
            let r = id.checked_sub(1).and_then(|i| self.records.get(i))
                .ok_or("journal line not found")?;
            if selected.iter().any(|(prior, _)| *prior == id) { return Err("duplicate line selection".into()); }
            if r.exchange.mode == Mode::Dream { return Err("fictional dreams cannot be restored or used as memory".into()); }
            selected.push((id, r));
        }
        Ok(selected)
    }

    pub fn sources(&self, selection: &str) -> Result<Vec<MemorySource>> {
        Ok(self.select(selection)?.into_iter().map(|(line, r)| MemorySource {
            journal: self.name.clone(),
            line,
            mode: r.exchange.mode,
            input_excerpt: excerpt(&r.exchange.input, 1000).to_owned(),
            output_excerpt: excerpt(&r.exchange.output, 1500).to_owned(),
        }).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CHAT: &str = r#"{"exchange":{"mode":"chat","input":"hello","output":"world"},"perspectives":[]}"#;
    const DREAM: &str = r#"{"exchange":{"mode":"dream","input":"seed","output":"fiction"},"perspectives":[]}"#;
    #[test]
    fn legacy_journal_and_source_roundtrip() {
        let j = Journal::from_bytes("local.jsonl", CHAT.as_bytes()).unwrap();
        let sources = j.sources("1").unwrap();
        assert_eq!(sources[0].journal, "local.jsonl");
        assert_eq!(sources[0].input_excerpt, "hello");
        let mut r = j.entries().next().unwrap().1.clone();
        r.sources = sources;
        let line = serde_json::to_vec(&r).unwrap();
        let reloaded = Journal::from_bytes("other.jsonl", &line).unwrap();
        assert_eq!(reloaded.entries().next().unwrap().1.sources[0].line, 1);
    }
    #[test]
    fn rejects_invalid_or_fictional_selections() {
        let j = Journal::from_bytes("local", format!("{CHAT}\n{DREAM}\n").as_bytes()).unwrap();
        for bad in ["", "0", "2", "3", "1,1", "1,2", "1,"] {
            assert!(j.select(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn rejects_malformed_and_oversized_imports() {
        assert!(Journal::from_bytes("local", b"").is_err());
        assert!(Journal::from_bytes("local", format!("{CHAT}\n{{").as_bytes()).is_err());
        assert!(Journal::from_bytes("local", &vec![b'x'; MAX_BYTES + 1]).is_err());
        assert!(Journal::from_bytes("local", format!("{CHAT}\n").repeat(MAX_RECORDS + 1).as_bytes()).is_err());
    }
}
