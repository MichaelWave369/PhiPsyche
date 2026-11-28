//! Explicit, branching interpretations of an immutable journal excerpt.
//! Neither accepted notes nor model proposals become chat memory.
use crate::{excerpt, Inference, Journal, MemorySource, Mode, Psyche, Result, MAX_INPUT};
use serde::{Deserialize, Serialize};
use std::{fs::{File, OpenOptions}, io::{Read, Write}, path::Path};

const MAX_REVISIONS: usize = 36;
const MAX_TEXT: usize = 8192;
const MAX_FILE: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Operator,
    ReviewedModel { lens: Mode, question: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Revision {
    pub id: usize,
    pub parent: usize,
    pub origin: Origin,
    pub text: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u32,
    root: MemorySource,
    revisions: Vec<Revision>,
}

pub struct Lineage {
    snapshot: Snapshot,
    pending: Option<Revision>,
}

fn lens_allowed(mode: Mode) -> bool {
    matches!(mode, Mode::Depth | Mode::Flow | Mode::Novelty)
}
fn valid_text(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= MAX_TEXT
}

impl Lineage {
    pub fn start(journal: &Journal, line: usize) -> Result<Self> {
        let root = journal.sources(&line.to_string())?.pop().ok_or("missing root")?;
        let snapshot = Snapshot { version: 1, root, revisions: Vec::new() };
        Self::validate(&snapshot)?;
        Ok(Self { snapshot, pending: None })
    }
    pub fn root(&self) -> &MemorySource { &self.snapshot.root }
    pub fn revisions(&self) -> &[Revision] { &self.snapshot.revisions }
    pub fn pending(&self) -> Option<&Revision> { self.pending.as_ref() }
    pub fn reject(&mut self) { self.pending = None; }

    fn validate(s: &Snapshot) -> Result<()> {
        if s.version != 1 || s.root.line == 0 || s.root.mode == Mode::Dream ||
            s.root.journal.is_empty() || s.root.journal.len() > 32768 ||
            s.root.input_excerpt.trim().is_empty() || s.root.input_excerpt.len() > 1000 ||
            s.root.output_excerpt.len() > 1500 || s.revisions.len() > MAX_REVISIONS {
            return Err("invalid lineage root, version, or bounds".into());
        }
        for (i, r) in s.revisions.iter().enumerate() {
            if r.id != i + 1 || r.parent >= r.id || !valid_text(&r.text) {
                return Err("invalid revision ID, parent, or text".into());
            }
            if let Origin::ReviewedModel { lens, question } = &r.origin {
                if !lens_allowed(*lens) || !valid_text(question) {
                    return Err("invalid model revision origin".into());
                }
            }
        }
        Ok(())
    }
    fn check_parent(&self, parent: usize) -> Result<()> {
        if self.revisions().len() >= MAX_REVISIONS { return Err("lineage has reached 36 revisions".into()); }
        if parent > self.revisions().len() { return Err("parent revision not found".into()); }
        Ok(())
    }
    pub fn revise(&mut self, parent: usize, text: &str) -> Result<usize> {
        if self.pending.is_some() { return Err("accept or reject pending proposal first".into()); }
        self.check_parent(parent)?;
        if !valid_text(text) { return Err("revision must contain 1–8192 UTF-8 bytes".into()); }
        let id = self.revisions().len() + 1;
        self.snapshot.revisions.push(Revision { id, parent, origin: Origin::Operator, text: text.trim().to_owned() });
        Ok(id)
    }
    pub fn propose<I: Inference>(&mut self, psyche: &Psyche<I>, parent: usize, lens: Mode, question: &str) -> Result<&Revision> {
        if self.pending.is_some() { return Err("accept or reject pending proposal first".into()); }
        self.check_parent(parent)?;
        if !lens_allowed(lens) || !valid_text(question) || question.len() > MAX_INPUT {
            return Err("choose depth, flow or novelty and a bounded question".into());
        }
        let previous = if parent == 0 { None } else { self.revisions().get(parent - 1) };
        let data = serde_json::json!({
            "root_unverified_excerpt": {
                "line": self.root().line, "user_text": self.root().input_excerpt,
                "generated_text": self.root().output_excerpt
            },
            "selected_parent_interpretation": previous.map(|p| serde_json::json!({
                "id": p.id, "text": excerpt(&p.text, 3000)
            })),
            "question": question,
            "instruction": "Offer a tentative alternative interpretation. Distinguish source text from interpretation; identify uncertainty and plausible alternatives. Do not invent evidence or claim this is a diagnosis."
        }).to_string();
        let text = psyche.call(lens, &data)?;
        if !valid_text(&text) { return Err("proposal exceeds revision text limit".into()); }
        self.pending = Some(Revision {
            id: self.revisions().len() + 1, parent,
            origin: Origin::ReviewedModel { lens, question: question.trim().to_owned() }, text
        });
        self.pending.as_ref().ok_or_else(|| "proposal unavailable".into())
    }
    pub fn accept(&mut self) -> Result<usize> {
        let pending = self.pending.as_ref().ok_or("no pending proposal")?;
        self.check_parent(pending.parent)?;
        let r = self.pending.take().ok_or("no pending proposal")?;
        let id = r.id;
        self.snapshot.revisions.push(r);
        Ok(id)
    }
    /// Export accepted revisions only. Never overwrite an existing file.
    pub fn save(&self, path: &Path) -> Result<()> {
        Self::validate(&self.snapshot)?;
        let bytes = serde_json::to_vec_pretty(&self.snapshot)?;
        if bytes.len() > MAX_FILE { return Err("lineage export exceeds 2 MiB".into()); }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.open(path)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        Ok(())
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_FILE { return Err("lineage exceeds 2 MiB".into()); }
        let snapshot: Snapshot = serde_json::from_slice(bytes)?;
        Self::validate(&snapshot)?;
        Ok(Self { snapshot, pending: None })
    }
    pub fn load(path: &Path) -> Result<Self> {
        if !std::fs::metadata(path)?.is_file() { return Err("lineage must be a regular file".into()); }
        let mut bytes = Vec::new();
        File::open(path)?.take((MAX_FILE + 1) as u64).read_to_end(&mut bytes)?;
        Self::from_bytes(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Mock { calls: RefCell<Vec<String>>, fail: bool }
    impl Inference for Mock {
        fn complete(&self, _: &str, input: &str) -> Result<String> {
            self.calls.borrow_mut().push(input.to_owned());
            if self.fail { return Err("model unavailable".into()); }
            Ok("tentative reading".into())
        }
    }
    fn journal() -> Journal {
        Journal::from_bytes("private-path.jsonl", br#"{"exchange":{"mode":"chat","input":"river and freedom","output":"flow"},"perspectives":[]}
{"exchange":{"mode":"dream","input":"dream","output":"fiction"},"perspectives":[]}"#).unwrap()
    }
    #[test]
    fn branching_keeps_root_and_siblings() {
        let j = journal();
        let mut l = Lineage::start(&j, 1).unwrap();
        assert_eq!(l.revise(0, "first").unwrap(), 1);
        assert_eq!(l.revise(0, "alternative").unwrap(), 2);
        assert_eq!(l.revise(1, "refinement").unwrap(), 3);
        assert_eq!(l.revisions().iter().map(|r| r.parent).collect::<Vec<_>>(), vec![0,0,1]);
        assert_eq!(l.root().input_excerpt, "river and freedom");
        assert!(Lineage::start(&j, 2).is_err());
        assert!(l.revise(99, "bad").is_err());
    }
    #[test]
    fn proposal_isolated_until_accepted_or_rejected() {
        let mut p = Psyche::new(Mock { calls: RefCell::new(Vec::new()), fail: false });
        p.reflect(Mode::Chat, "private active chat").unwrap();
        let mut l = Lineage::start(&journal(), 1).unwrap();
        l.revise(0, "chosen parent").unwrap();
        l.revise(0, "unselected sibling").unwrap();
        l.propose(&p, 1, Mode::Depth, "another reading?").unwrap();
        assert_eq!(l.revisions().len(), 2);
        assert!(l.revise(0, "blocked").is_err());
        assert!(l.propose(&p, 0, Mode::Flow, "blocked").is_err());
        let calls = p.backend.calls.borrow();
        assert!(calls[1].contains("chosen parent"));
        assert!(!calls[1].contains("unselected sibling"));
        assert!(!calls[1].contains("private active chat"));
        assert!(!calls[1].contains("private-path"));
        drop(calls);
        l.reject();
        assert!(l.accept().is_err());
        l.propose(&p, 1, Mode::Flow, "try again").unwrap();
        assert_eq!(l.accept().unwrap(), 3);
        assert!(matches!(&l.revisions()[2].origin, Origin::ReviewedModel { lens: Mode::Flow, .. }));
        assert_eq!(p.history().len(), 1);
    }
    #[test]
    fn failed_and_invalid_proposals_do_not_change_lineage() {
        let p = Psyche::new(Mock { calls: RefCell::new(Vec::new()), fail: true });
        let mut l = Lineage::start(&journal(), 1).unwrap();
        assert!(l.propose(&p, 0, Mode::Dream, "bad lens").is_err());
        assert!(p.backend.calls.borrow().is_empty());
        assert!(l.propose(&p, 0, Mode::Novelty, "try").is_err());
        assert!(l.pending().is_none());
        assert!(l.revisions().is_empty());
    }
    #[test]
    fn snapshot_roundtrip_excludes_pending_and_rejects_invalid_ancestry() {
        let p = Psyche::new(Mock { calls: RefCell::new(Vec::new()), fail: false });
        let mut l = Lineage::start(&journal(), 1).unwrap();
        l.revise(0, "first").unwrap();
        l.propose(&p, 1, Mode::Depth, "try").unwrap();
        let bytes = serde_json::to_vec(&l.snapshot).unwrap();
        let restored = Lineage::from_bytes(&bytes).unwrap();
        assert_eq!(restored.revisions().len(), 1);
        assert!(restored.pending().is_none());
        l.snapshot.revisions[0].parent = 1;
        assert!(Lineage::from_bytes(&serde_json::to_vec(&l.snapshot).unwrap()).is_err());
        assert!(Lineage::from_bytes(b"{}").is_err());
        assert!(Lineage::from_bytes(&vec![0; MAX_FILE + 1]).is_err());
    }
    #[test]
    fn bounds_and_non_overwriting_export() {
        let mut l = Lineage::start(&journal(), 1).unwrap();
        assert!(l.revise(0, &"x".repeat(MAX_TEXT + 1)).is_err());
        for _ in 0..MAX_REVISIONS { l.revise(0, "note").unwrap(); }
        assert!(l.revise(0, "overflow").is_err());
        let path = std::env::temp_dir().join(format!("phipsyche-lineage-{}-{}.json", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        l.save(&path).unwrap();
        assert!(l.save(&path).is_err());
        assert_eq!(Lineage::load(&path).unwrap().revisions().len(), MAX_REVISIONS);
        std::fs::remove_file(path).unwrap();
    }
}
