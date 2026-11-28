//! Local explicit snapshot storage. No automatic ingestion or inference.
use phipsyche::{Exchange, Mode, Reflection, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

const MAX_ROWS: i64 = 256;
const MAX_BLOB: usize = 8 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ArchiveAction {
    List { query: String },
    SaveSession { title: String, parent: Option<i64> },
    OpenSession { id: i64 },
    SaveDream { title: String },
    InspectDream { id: i64 },
    DeleteSession { id: i64 },
    DeleteDream { id: i64 },
}

#[derive(Serialize)]
pub struct Entry {
    pub id: i64,
    pub title: String,
    pub model: String,
    pub parent: Option<i64>,
    pub created: String,
}

pub struct Store(Connection);

fn title_ok(title: &str) -> Result<&str> {
    let t = title.trim();
    if t.is_empty() || t.len() > 256 { return Err("title must contain 1–256 UTF-8 bytes".into()); }
    Ok(t)
}

fn validate_context(history: &[Exchange]) -> Result<()> {
    if history.is_empty() || history.len() > 6 || history.iter().any(|e|
        e.mode == Mode::Dream || e.input.trim().is_empty() || e.input.len() > 8192 ||
        e.output.trim().is_empty() || e.output.len() > 262144) {
        return Err("invalid or empty completed context".into());
    }
    Ok(())
}

fn validate_dream(dream: &Reflection) -> Result<()> {
    let e = &dream.exchange;
    if e.mode != Mode::Dream || e.input.trim().is_empty() || e.input.len() > 8192 ||
        e.output.trim().is_empty() || e.output.len() > 262144 ||
        !dream.perspectives.is_empty() || dream.sources.len() > 3 {
        return Err("only a completed dream can be archived".into());
    }
    Ok(())
}

fn encode<T: Serialize + ?Sized>(value: &T) -> Result<String> {
    let payload = serde_json::to_string(value)?;
    if payload.len() > MAX_BLOB { return Err("snapshot exceeds size limit".into()); }
    Ok(payload)
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> { Self::init(Connection::open(path)?) }
    fn init(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(3))?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;")?;
        let tx = conn.transaction()?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        match version {
            0 => tx.execute_batch("
                CREATE TABLE sessions (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    title TEXT NOT NULL, model TEXT NOT NULL,
                    parent INTEGER REFERENCES sessions(id) ON DELETE SET NULL,
                    payload TEXT NOT NULL, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                );
                CREATE TABLE dreams (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    title TEXT NOT NULL, model TEXT NOT NULL,
                    payload TEXT NOT NULL, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                );
                PRAGMA user_version=1;")?,
            1 => {},
            _ => return Err("unsupported archive schema version".into()),
        }
        tx.commit()?;
        Ok(Self(conn))
    }

    pub fn save_session(&mut self, title: &str, model: &str, parent: Option<i64>, history: &[Exchange]) -> Result<i64> {
        let title = title_ok(title)?;
        validate_context(history)?;
        let payload = encode(history)?;
        let tx = self.0.transaction()?;
        let count: i64 = tx.query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))?;
        if count >= MAX_ROWS { return Err("session archive full (256 snapshots)".into()); }
        tx.execute("INSERT INTO sessions(title,model,parent,payload) VALUES (?1,?2,?3,?4)",
            params![title,model,parent,payload])?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    pub fn open_session(&self, id: i64) -> Result<Vec<Exchange>> {
        let payload: String = self.0.query_row("SELECT payload FROM sessions WHERE id=?1 AND length(CAST(payload AS BLOB))<=?2",
            params![id,MAX_BLOB as i64], |r| r.get(0)).optional()?.ok_or("session not found or oversized")?;
        let history: Vec<Exchange> = serde_json::from_str(&payload)?;
        validate_context(&history)?;
        Ok(history)
    }

    pub fn save_dream(&mut self, title: &str, model: &str, dream: &Reflection) -> Result<i64> {
        let title = title_ok(title)?;
        validate_dream(dream)?;
        let payload = encode(dream)?;
        let tx = self.0.transaction()?;
        let count: i64 = tx.query_row("SELECT count(*) FROM dreams", [], |r| r.get(0))?;
        if count >= MAX_ROWS { return Err("dream archive full (256 records)".into()); }
        tx.execute("INSERT INTO dreams(title,model,payload) VALUES (?1,?2,?3)",params![title,model,payload])?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    pub fn inspect_dream(&self, id: i64) -> Result<Reflection> {
        let payload: String = self.0.query_row("SELECT payload FROM dreams WHERE id=?1 AND length(CAST(payload AS BLOB))<=?2",
            params![id,MAX_BLOB as i64], |r| r.get(0)).optional()?.ok_or("dream not found or oversized")?;
        let dream: Reflection = serde_json::from_str(&payload)?;
        validate_dream(&dream)?;
        Ok(dream)
    }

    pub fn list(&self, query: &str, dreams: bool) -> Result<Vec<Entry>> {
        if query.len() > 1024 { return Err("search exceeds 1024 UTF-8 bytes".into()); }
        // Search literal substrings, not wildcard expressions. Dream payload search
        // includes serialized source excerpts. List returns metadata, not payloads.
        let sql = if dreams {
            "SELECT id,title,model,NULL,created FROM dreams WHERE instr(lower(title),lower(?1))>0 OR instr(lower(payload),lower(?1))>0 ORDER BY id DESC LIMIT 256"
        } else {
            "SELECT id,title,model,parent,created FROM sessions WHERE instr(lower(title),lower(?1))>0 ORDER BY id DESC LIMIT 256"
        };
        let mut stmt = self.0.prepare(sql)?;
        let rows = stmt.query_map([query.trim()], |r| Ok(Entry {
            id:r.get(0)?, title:r.get(1)?, model:r.get(2)?, parent:r.get(3)?, created:r.get(4)?,
        }))?;
        Ok(rows.collect::<std::result::Result<Vec<_>,_>>()?)
    }

    pub fn delete(&mut self, id: i64, dreams: bool) -> Result<()> {
        let sql = if dreams { "DELETE FROM dreams WHERE id=?1" } else { "DELETE FROM sessions WHERE id=?1" };
        if self.0.execute(sql,[id])? != 1 { return Err("archive record not found".into()); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn exchange(mode: Mode) -> Exchange { Exchange {mode,input:"river freedom".into(),output:"reflection".into()} }
    fn dream() -> Reflection { Reflection { exchange:exchange(Mode::Dream), perspectives:vec![], sources:vec![] } }
    fn mem() -> Store { Store::init(Connection::open_in_memory().unwrap()).unwrap() }

    #[test]
    fn explicit_snapshot_branch_and_delete() {
        let mut s=mem();
        let first=s.save_session("First","mock",None,&[exchange(Mode::Chat)]).unwrap();
        let child=s.save_session("Branch","mock",Some(first),&[exchange(Mode::Flow)]).unwrap();
        assert_eq!(s.list("",false).unwrap()[0].parent,Some(first));
        assert_eq!(s.open_session(child).unwrap()[0].mode,Mode::Flow);
        assert!(s.save_session("bad","mock",Some(999),&[exchange(Mode::Chat)]).is_err());
        s.delete(first,false).unwrap();
        assert_eq!(s.list("",false).unwrap()[0].parent,None);
        assert!(s.open_session(first).is_err());
        assert!(s.open_session(child).is_ok());
    }
    #[test]
    fn dreams_separate_and_literal_search() {
        let mut s=mem();
        assert!(s.save_session("bad","mock",None,&[exchange(Mode::Dream)]).is_err());
        let id=s.save_dream("100% dream","mock",&dream()).unwrap();
        assert_eq!(s.list("river",true).unwrap().len(),1);
        assert_eq!(s.list("%",true).unwrap().len(),1);
        assert!(s.list("_",true).unwrap().is_empty());
        assert!(s.list("",false).unwrap().is_empty());
        assert_eq!(s.inspect_dream(id).unwrap().exchange.mode,Mode::Dream);
        s.delete(id,true).unwrap();
        assert!(s.inspect_dream(id).is_err());
    }
    #[test]
    fn persists_across_reopen_and_rejects_unknown_schema() {
        let path=std::env::temp_dir().join(format!("phipsyche-archive-{}-{}.sqlite",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        {
            let mut s=Store::open(&path).unwrap();
            s.save_session("saved","mock",None,&[exchange(Mode::Chat)]).unwrap();
            s.save_dream("dream","mock",&dream()).unwrap();
        }
        {
            let s=Store::open(&path).unwrap();
            assert_eq!(s.list("",false).unwrap().len(),1);
            assert_eq!(s.list("",true).unwrap().len(),1);
            s.0.execute_batch("PRAGMA user_version=99").unwrap();
        }
        assert!(Store::open(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
