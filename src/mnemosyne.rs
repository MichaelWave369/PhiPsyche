//! R0.4 offline review bridge. No runtime access to PhiMemory9 or its database.
use crate::Result;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs::{File, OpenOptions}, io::{Read, Write}, path::Path};

const MAX_EXPORT: usize = 1024 * 1024;
const MAX_PLAN: usize = 16384;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub schema: String,
    pub memory_id: String,
    pub mode: String,
    pub lineage: Vec<Ancestor>,
    pub event_count: u64,
    pub warning: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ancestor {
    pub id: String,
    pub parent_memory_id: Option<String>,
    pub blob_id: String,
    pub status: String,
    pub content_sha256: String,
}

fn hex(s: &str, length: usize) -> bool {
    s.len() == length && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Metadata {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_EXPORT { return Err("metadata export exceeds 1 MiB".into()); }
        let p: Self = serde_json::from_slice(bytes)?;
        if p.schema != "phi-memory9/privacy-export-r0.4" || p.mode != "metadata_only" ||
            !hex(&p.memory_id, 32) || p.lineage.is_empty() || p.lineage.len() > 256 ||
            p.warning.len() > 1024 {
            return Err("unsupported or invalid metadata-only export".into());
        }
        let mut ids = BTreeSet::new();
        let mut parent: Option<&str> = None;
        for a in &p.lineage {
            if !hex(&a.id, 32) || !hex(&a.blob_id, 32) || !hex(&a.content_sha256, 64) ||
                !matches!(a.status.as_str(), "active" | "retired") ||
                a.parent_memory_id.as_deref() != parent || !ids.insert(a.id.as_str()) {
                return Err("invalid metadata lineage".into());
            }
            parent = Some(a.id.as_str());
        }
        if parent != Some(p.memory_id.as_str()) { return Err("target is not lineage tip".into()); }
        Ok(p)
    }
}

#[derive(Debug, Serialize)]
pub struct EnterPlan {
    schema: &'static str,
    action: &'static str,
    blob_id: String,
    reason: String,
    content: String,
    source_ref: String,
}

impl EnterPlan {
    /// Only explicit operator text is accepted; no model output or archive is read.
    /// The caller must still review/apply the plan using PhiMemory9's own CLI.
    pub fn new(blob_id: &str, reason: &str, content: &str, source_ref: &str) -> Result<Self> {
        if !hex(blob_id, 32) || reason.trim().is_empty() || reason.chars().count() > 512 ||
            content.trim().is_empty() || content.chars().count() > 8192 ||
            source_ref.chars().count() > 1024 {
            return Err("invalid ENTER plan fields".into());
        }
        let p = Self {
            schema: "phi-memory9/operator-plan-r0.4", action: "enter",
            blob_id: blob_id.to_owned(), reason: reason.to_owned(),
            content: content.to_owned(), source_ref: source_ref.to_owned(),
        };
        p.bytes()?;
        Ok(p)
    }
    pub fn bytes(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > MAX_PLAN { return Err("serialized plan exceeds 16 KiB".into()); }
        Ok(bytes)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let bytes = self.bytes()?;
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        { use std::os::unix::fs::OpenOptionsExt; opts.mode(0o600); }
        let mut f = opts.open(path)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        Ok(())
    }
}

pub fn read_local(path: &Path, limit: usize) -> Result<Vec<u8>> {
    if !std::fs::metadata(path)?.is_file() { return Err("expected regular file".into()); }
    let mut bytes = Vec::new();
    File::open(path)?.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > limit { return Err("file exceeds size limit".into()); }
    Ok(bytes)
}

pub fn inspect(path: &Path) -> Result<Metadata> {
    Metadata::parse(&read_local(path, MAX_EXPORT)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn packet() -> serde_json::Value {
        serde_json::json!({"schema":"phi-memory9/privacy-export-r0.4","mode":"metadata_only",
            "memory_id":"b".repeat(32),"event_count":4,"warning":"unverified",
            "lineage":[{"id":"a".repeat(32),"parent_memory_id":null,"blob_id":"c".repeat(32),"status":"retired","content_sha256":"d".repeat(64)},
                {"id":"b".repeat(32),"parent_memory_id":"a".repeat(32),"blob_id":"c".repeat(32),"status":"active","content_sha256":"e".repeat(64)}]})
    }
    fn parse(p: &serde_json::Value) -> Result<Metadata> { Metadata::parse(&serde_json::to_vec(p)?) }
    #[test]
    fn valid_ancestry_and_reject_full_or_unknown() {
        let mut p=packet();
        assert_eq!(parse(&p).unwrap().lineage.len(),2);
        p["lineage"][0]["content"]="private".into();
        assert!(parse(&p).is_err());
        let mut p=packet();
        p["mode"]="full_operator_approved".into();
        assert!(parse(&p).is_err());
    }
    #[test]
    fn bad_chain_tip_and_digest_refused() {
        let mut p=packet(); p["lineage"][1]["parent_memory_id"]=serde_json::Value::Null;
        assert!(parse(&p).is_err());
        let mut p=packet(); p["memory_id"]="a".repeat(32).into();
        assert!(parse(&p).is_err());
        let mut p=packet(); p["lineage"][0]["content_sha256"]="invalid".into();
        assert!(parse(&p).is_err());
    }
    #[test]
    fn plan_matches_contract_and_limits() {
        let p=EnterPlan::new(&"a".repeat(32),"review","a thought 🌱","operator:note").unwrap();
        let v:serde_json::Value=serde_json::from_slice(&p.bytes().unwrap()).unwrap();
        assert_eq!(v["action"],"enter");
        assert_eq!(v.as_object().unwrap().len(),6);
        assert!(EnterPlan::new("bad","review","note","").is_err());
        assert!(EnterPlan::new(&"a".repeat(32)," ","note","").is_err());
        assert!(EnterPlan::new(&"a".repeat(32),"review",&"🌱".repeat(8192),"").is_err());
    }
    #[test]
    fn no_overwrite_and_duplicate_fields_rejected() {
        let path=std::env::temp_dir().join(format!("mnemosyne-{}-{}.json",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let p=EnterPlan::new(&"a".repeat(32),"review","note","").unwrap();
        p.save(&path).unwrap();
        assert!(p.save(&path).is_err());
        std::fs::remove_file(path).unwrap();
        let raw=serde_json::to_string(&packet()).unwrap();
        let duplicated=format!("{{\"schema\":\"duplicate\",{}", &raw[1..]);
        assert!(Metadata::parse(duplicated.as_bytes()).is_err());
    }
}
