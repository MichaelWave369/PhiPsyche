use phipsyche::{
    garden::Garden, metamorphosis::Lineage, Inference, Journal, Mode, Psyche, Reflection, Result,
};
use crate::archive::{ArchiveAction, Store};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs::OpenOptions, io::Write, path::Path};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    View,
    Reset { model: String, #[serde(default)] provider: phipsyche::backends::Provider },
    Reflect { mode: Mode, input: String },
    LoadJournal { name: String, text: String },
    Inspect { line: usize },
    Find { query: String },
    Related { line: usize },
    Restore { ids: String },
    DreamMemory { ids: String, seed: String },
    SaveReflection { path: String },
    Reframe { line: usize },
    Revise { parent: usize, text: String },
    Propose { parent: usize, lens: Mode, question: String },
    Accept,
    Reject,
    SaveLineage { path: String },
    LoadLineage { text: String },
    CloseLineage,
    Clear,
}

pub struct Workspace<I> {
    psyche: Psyche<I>,
    model: String,
    journal: Option<Journal>,
    lineage: Option<Lineage>,
    last: Option<Reflection>,
}

impl<I: Inference> Workspace<I> {
    pub fn new(backend: I, model: String) -> Self {
        Self { psyche: Psyche::new(backend), model, journal: None, lineage: None, last: None }
    }

    pub fn view(&self) -> Value {
        let (entries, links, themes) = if let Some(j) = &self.journal {
            let entries = j.entries().map(|(line, r)| json!({
                "line": line, "mode": r.exchange.mode,
                "preview": r.exchange.input.chars().take(120).collect::<String>()
            })).collect::<Vec<_>>();
            let garden = Garden::new(j);
            let links = garden.links().into_iter().map(|l| json!({
                "left": l.left, "right": l.right, "score": l.score, "terms": l.terms
            })).collect::<Vec<_>>();
            (entries, links, garden.themes())
        } else { (Vec::new(), Vec::new(), Vec::new()) };
        let lineage = self.lineage.as_ref().map(|l| json!({
            "root": l.root(), "revisions": l.revisions(), "pending": l.pending()
        }));
        json!({
            "model": self.model, "history": self.psyche.history(), "last": self.last,
            "entries": entries, "links": links, "themes": themes, "lineage": lineage
        })
    }

    pub fn compare_journal<E: phipsyche::resonance::Embed>(&self, backend: &E, ids: &str, query: &str, threshold: f64) -> Result<Value> {
        crate::convergence::journal_compare(backend,self.journal.as_ref().ok_or("no staged journal")?,ids,query,threshold)
    }

    pub fn apply_stream(&mut self, action: Action, control: &phipsyche::streaming::RunControl,
        emit: &mut dyn FnMut(phipsyche::streaming::Event) -> Result<()>) -> Result<Value> {
        self.last = None;
        let record = match action {
            Action::Reflect { mode, input } => self.psyche.reflect_stream(mode, &input, control, emit)?,
            Action::DreamMemory { ids, seed } => self.psyche.dream_memory_stream(
                self.journal.as_ref().ok_or("no staged journal")?, &ids, &seed, control, emit)?,
            _ => return Err("unsupported streaming action".into()),
        };
        self.last = Some(record);
        Ok(json!({"state": self.view(), "detail": null}))
    }

    pub fn archive(&mut self, store: &mut Store, action: ArchiveAction) -> Result<Value> {
        let detail = match action {
            ArchiveAction::List { query } => json!({"sessions":store.list(&query,false)?, "dreams":store.list(&query,true)?}),
            ArchiveAction::SaveSession { title, parent } => json!({"id":store.save_session(&title,&self.model,parent,self.psyche.history())?}),
            ArchiveAction::OpenSession { id } => {
                self.psyche.restore_context(store.open_session(id)?)?;
                self.last = None;
                json!({"id":id})
            }
            ArchiveAction::SaveDream { title } => json!({"id":store.save_dream(&title,&self.model,self.last.as_ref().ok_or("no completed dream")?)?}),
            ArchiveAction::InspectDream { id } => serde_json::to_value(store.inspect_dream(id)?)?,
            ArchiveAction::DeleteSession { id } => { store.delete(id,false)?; Value::Null }
            ArchiveAction::DeleteDream { id } => { store.delete(id,true)?; Value::Null }
        };
        Ok(json!({"state":self.view(),"detail":detail}))
    }

    pub fn apply(&mut self, action: Action) -> Result<Value> {
        let mut detail = Value::Null;
        match action {
            Action::View => {}
            Action::Reset { .. } => return Err("reset is handled by the host".into()),
            Action::Reflect { mode, input } => {
                self.last = None;
                self.last = Some(self.psyche.reflect(mode, &input)?);
            }
            Action::LoadJournal { name, text } => {
                self.journal = None;
                if name.is_empty() || name.len() > 1024 { return Err("invalid journal label".into()); }
                self.journal = Some(Journal::from_bytes(&name, text.as_bytes())?);
            }
            Action::Inspect { line } => {
                let j = self.journal.as_ref().ok_or("no staged journal")?;
                let (_, r) = j.entries().find(|(id, _)| *id == line).ok_or("line not found")?;
                detail = serde_json::to_value(r)?;
            }
            Action::Find { query } => {
                let g = Garden::new(self.journal.as_ref().ok_or("no staged journal")?);
                detail = json!(g.discover(&query)?.into_iter().map(|h|
                    json!({"line":h.line,"score":h.score,"terms":h.terms})).collect::<Vec<_>>());
            }
            Action::Related { line } => {
                let g = Garden::new(self.journal.as_ref().ok_or("no staged journal")?);
                detail = json!(g.related(line)?.into_iter().map(|h|
                    json!({"line":h.line,"score":h.score,"terms":h.terms})).collect::<Vec<_>>());
            }
            Action::Restore { ids } => {
                self.psyche.restore(self.journal.as_ref().ok_or("no staged journal")?, &ids)?;
                self.last = None;
            }
            Action::DreamMemory { ids, seed } => {
                self.last = None;
                self.last = Some(self.psyche.dream_with_memory(
                    self.journal.as_ref().ok_or("no staged journal")?, &ids, &seed)?);
            }
            Action::SaveReflection { path } => {
                let r = self.last.as_ref().ok_or("no completed reflection")?;
                let mut bytes = serde_json::to_vec(r)?;
                bytes.push(b'\n');
                save_new(Path::new(&path), &bytes)?;
            }
            Action::Reframe { line } => {
                if self.lineage.is_some() { return Err("close the current lineage first".into()); }
                self.lineage = Some(Lineage::start(self.journal.as_ref().ok_or("no staged journal")?, line)?);
            }
            Action::Revise { parent, text } => {
                self.lineage.as_mut().ok_or("no lineage")?.revise(parent, &text)?;
            }
            Action::Propose { parent, lens, question } => {
                self.lineage.as_mut().ok_or("no lineage")?.propose(&self.psyche, parent, lens, &question)?;
            }
            Action::Accept => { self.lineage.as_mut().ok_or("no lineage")?.accept()?; }
            Action::Reject => { self.lineage.as_mut().ok_or("no lineage")?.reject(); }
            Action::SaveLineage { path } => self.lineage.as_ref().ok_or("no lineage")?.save(Path::new(&path))?,
            Action::LoadLineage { text } => {
                if self.lineage.is_some() { return Err("close the current lineage first".into()); }
                self.lineage = Some(Lineage::from_bytes(text.as_bytes())?);
            }
            Action::CloseLineage => self.lineage = None,
            Action::Clear => {
                self.psyche.clear();
                self.journal = None;
                self.lineage = None;
                self.last = None;
            }
        }
        Ok(json!({"state": self.view(), "detail": detail}))
    }
}

fn save_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Mock(RefCell<Vec<String>>);
    impl Inference for Mock {
        fn complete(&self, _: &str, input: &str) -> Result<String> {
            self.0.borrow_mut().push(input.to_owned());
            Ok("tentative output".into())
        }
    }
    fn stage(w: &mut Workspace<Mock>) {
        let text = r#"{"exchange":{"mode":"chat","input":"river freedom","output":"flow"},"perspectives":[]}
{"exchange":{"mode":"chat","input":"river imagination","output":"possibility"},"perspectives":[]}
{"exchange":{"mode":"dream","input":"river fiction","output":"story"},"perspectives":[]}"#;
        w.apply(Action::LoadJournal { name: "fixture".into(), text: text.into() }).unwrap();
    }
    #[test]
    fn garden_and_dream_keep_chat_separate() {
        let mut w = Workspace::new(Mock::default(), "mock".into());
        stage(&mut w);
        let found = w.apply(Action::Find { query: "river".into() }).unwrap();
        assert_eq!(found["detail"].as_array().unwrap().len(), 2);
        assert_eq!(found["state"]["history"].as_array().unwrap().len(), 0);
        w.apply(Action::DreamMemory { ids: "1,2".into(), seed: "moon".into() }).unwrap();
        assert_eq!(w.view()["last"]["sources"].as_array().unwrap().len(), 2);
        assert_eq!(w.view()["history"].as_array().unwrap().len(), 0);
        assert!(w.apply(Action::Restore { ids: "3".into() }).is_err());
    }
    #[test]
    fn pending_and_accepted_revisions_are_distinct() {
        let mut w = Workspace::new(Mock::default(), "mock".into());
        stage(&mut w);
        w.apply(Action::Reframe { line: 1 }).unwrap();
        w.apply(Action::Propose { parent: 0, lens: Mode::Depth, question: "why?".into() }).unwrap();
        assert!(w.view()["lineage"]["pending"].is_object());
        assert_eq!(w.view()["lineage"]["revisions"].as_array().unwrap().len(), 0);
        w.apply(Action::Accept).unwrap();
        assert!(w.view()["lineage"]["pending"].is_null());
        assert_eq!(w.view()["lineage"]["revisions"].as_array().unwrap().len(), 1);
        w.apply(Action::Clear).unwrap();
        assert!(w.view()["lineage"].is_null());
        assert_eq!(w.view()["entries"].as_array().unwrap().len(), 0);
    }
    #[test]
    fn awakening_lifecycle_persists_only_explicit_completed_records() {
        use phipsyche::streaming::{Event,RunControl};
        let path=std::env::temp_dir().join(format!("awakening-{}-{}.sqlite",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut w=Workspace::new(Mock::default(),"fixture".into());
        let mut store=Store::open(&path).unwrap();
        stage(&mut w);
        let control=RunControl::default();
        w.apply_stream(Action::Reflect{mode:Mode::Council,input:"freedom".into()},&control,&mut |_|Ok(())).unwrap();
        assert_eq!(w.view()["last"]["perspectives"].as_array().unwrap().len(),3);
        assert_eq!(w.view()["history"].as_array().unwrap().len(),1);
        assert!(store.list("",false).unwrap().is_empty());
        let cancelled=RunControl::default();
        assert!(w.apply_stream(Action::Reflect{mode:Mode::Chat,input:"discard me".into()},&cancelled,&mut |e|{
            if matches!(e,Event::Delta{..}){cancelled.cancel();}
            Ok(())
        }).is_err());
        assert!(w.view()["last"].is_null());
        assert_eq!(w.view()["history"].as_array().unwrap().len(),1);
        let saved=w.archive(&mut store,ArchiveAction::SaveSession{title:"Council".into(),parent:None}).unwrap()["detail"]["id"].as_i64().unwrap();
        w.apply_stream(Action::DreamMemory{ids:"1,2".into(),seed:"moon".into()},&RunControl::default(),&mut |_|Ok(())).unwrap();
        assert_eq!(w.view()["last"]["sources"].as_array().unwrap().len(),2);
        assert_eq!(w.view()["history"].as_array().unwrap().len(),1);
        let dream=w.archive(&mut store,ArchiveAction::SaveDream{title:"Fiction".into()}).unwrap()["detail"]["id"].as_i64().unwrap();
        w.apply(Action::Reframe{line:1}).unwrap();
        w.apply(Action::Propose{parent:0,lens:Mode::Depth,question:"why?".into()}).unwrap();
        w.apply(Action::Reject).unwrap();
        assert!(w.view()["lineage"]["pending"].is_null());
        w.apply(Action::Clear).unwrap();
        drop(store);
        let mut reopened=Store::open(&path).unwrap();
        let mut fresh=Workspace::new(Mock::default(),"fixture".into());
        fresh.archive(&mut reopened,ArchiveAction::OpenSession{id:saved}).unwrap();
        assert_eq!(fresh.view()["history"][0]["input"],"freedom");
        assert!(fresh.view()["last"].is_null());
        let inspected=fresh.archive(&mut reopened,ArchiveAction::InspectDream{id:dream}).unwrap();
        assert_eq!(inspected["detail"]["exchange"]["mode"],"dream");
        assert_eq!(fresh.view()["history"].as_array().unwrap().len(),1);
        fresh.archive(&mut reopened,ArchiveAction::DeleteSession{id:saved}).unwrap();
        fresh.archive(&mut reopened,ArchiveAction::DeleteDream{id:dream}).unwrap();
        assert!(reopened.list("",false).unwrap().is_empty());
        assert!(reopened.list("",true).unwrap().is_empty());
        drop(reopened);std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn invalid_import_clears_staged_records_and_preserves_chat() {
        let mut w = Workspace::new(Mock::default(), "mock".into());
        stage(&mut w);
        w.apply(Action::Reflect { mode: Mode::Chat, input: "hello".into() }).unwrap();
        assert!(w.apply(Action::LoadJournal { name: "bad".into(), text: "{}".into() }).is_err());
        assert_eq!(w.view()["entries"].as_array().unwrap().len(), 0);
        assert_eq!(w.view()["history"].as_array().unwrap().len(), 1);
    }
}
