//! Explicit local semantic discovery. No chat, generated output, or dream ingestion.
use crate::{garden::Garden, Journal, Mode, Result, MAX_INPUT};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, io::Read, time::Duration};

const MAX_SCOPE: usize = 32;
const MAX_DIM: usize = 4096;
const MAX_WIRE: usize = 8 * 1024 * 1024;
const TOP: usize = 9;

pub trait Embed {
    fn embed(&self, inputs: &[&str]) -> Result<Vec<Vec<f64>>>;
}

pub struct LocalEmbed {
    client: reqwest::blocking::Client,
    model: String,
}
impl LocalEmbed {
    pub fn new(model: &str) -> Result<Self> {
        // A model label cannot attest to the server's actual network behavior.
        if model.is_empty() || model.len() > 160 ||
            !model.bytes().all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b)) ||
            model.to_ascii_lowercase().contains("cloud") {
            return Err("choose an installed local embedding model tag".into());
        }
        let client = reqwest::blocking::Client::builder().no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5)).timeout(Duration::from_secs(180)).build()?;
        Ok(Self { client, model: model.into() })
    }
}
impl Embed for LocalEmbed {
    fn embed(&self, inputs: &[&str]) -> Result<Vec<Vec<f64>>> {
        if inputs.is_empty() || inputs.len() > MAX_SCOPE + 1 ||
            inputs.iter().any(|t| t.trim().is_empty() || t.len() > MAX_INPUT) {
            return Err("invalid embedding batch".into());
        }
        #[derive(Deserialize)]
        struct Reply { embeddings: Vec<Vec<f64>> }
        let response = self.client.post("http://127.0.0.1:11434/api/embed")
            .json(&serde_json::json!({"model":self.model,"input":inputs,"truncate":false}))
            .send()?.error_for_status()?;
        let mut bytes = Vec::new();
        response.take((MAX_WIRE + 1) as u64).read_to_end(&mut bytes)?;
        if bytes.len() > MAX_WIRE { return Err("embedding response exceeds 8 MiB".into()); }
        Ok(serde_json::from_slice::<Reply>(&bytes)?.embeddings)
    }
}

#[derive(Debug, Serialize)]
pub struct Hit {
    pub line: usize,
    pub cosine: f64,
}
#[derive(Debug, Serialize)]
pub struct Comparison {
    pub scope: Vec<usize>,
    pub semantic: Vec<Hit>,
    pub lexical: Vec<usize>,
    pub threshold: f64,
}

/// Explicit line IDs only. No implicit whole-journal embedding.
pub fn scope(journal: &Journal, ids: &str) -> Result<Vec<usize>> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for token in ids.split(',') {
        if result.len() >= MAX_SCOPE { return Err("select at most 32 entries".into()); }
        let id: usize = token.trim().parse()?;
        let (_, r) = journal.entries().find(|(n, _)| *n == id).ok_or("line not found")?;
        if r.exchange.mode == Mode::Dream || !seen.insert(id) {
            return Err("dream or duplicate line selection".into());
        }
        result.push(id);
    }
    if result.is_empty() { return Err("empty selection".into()); }
    Ok(result)
}

fn normalize(v: &[f64]) -> Result<Vec<f64>> {
    if v.is_empty() || v.len() > MAX_DIM || v.iter().any(|x| !x.is_finite()) {
        return Err("invalid embedding vector".into());
    }
    let scale = v.iter().map(|x| x.abs()).fold(0.0_f64, f64::max);
    if scale == 0.0 { return Err("zero embedding vector".into()); }
    let norm = v.iter().map(|x| (x / scale).powi(2)).sum::<f64>().sqrt();
    Ok(v.iter().map(|x| (x / scale) / norm).collect())
}

pub fn compare<E: Embed>(backend: &E, journal: &Journal, ids: &str, query: &str, threshold: f64) -> Result<Comparison> {
    if query.trim().is_empty() || query.len() > MAX_INPUT ||
        !threshold.is_finite() || !(-1.0..=1.0).contains(&threshold) {
        return Err("invalid query or cosine threshold".into());
    }
    let scope = scope(journal, ids)?;
    let mut inputs = vec![query];
    let mut lexical_rows = Vec::new();
    for id in &scope {
        let (_, r) = journal.entries().find(|(n, _)| n == id).ok_or("line not found")?;
        inputs.push(&r.exchange.input);
        // Build a scoped lexical corpus with no generated text; map its line IDs back.
        lexical_rows.push(serde_json::json!({
            "exchange":{"mode":"chat","input":r.exchange.input,"output":"excluded"},
            "perspectives":[]
        }).to_string());
    }
    let scoped = Journal::from_bytes("scoped-local", lexical_rows.join("\n").as_bytes())?;
    let lexical = Garden::new(&scoped).discover(query)?.into_iter().map(|h| scope[h.line-1]).collect();
    let raw = backend.embed(&inputs)?;
    if raw.len() != inputs.len() { return Err("embedding count mismatch".into()); }
    let q = normalize(&raw[0])?;
    let mut semantic = Vec::new();
    for (id, vector) in scope.iter().zip(&raw[1..]) {
        if vector.len() != q.len() { return Err("embedding dimension mismatch".into()); }
        let v = normalize(vector)?;
        let cosine = q.iter().zip(&v).map(|(a,b)| a*b).sum::<f64>().clamp(-1.0,1.0);
        if cosine >= threshold { semantic.push(Hit { line:*id, cosine }); }
    }
    semantic.sort_by(|a,b| b.cosine.total_cmp(&a.cosine).then_with(|| a.line.cmp(&b.line)));
    semantic.truncate(TOP);
    Ok(Comparison { scope, semantic, lexical, threshold })
}

#[derive(Serialize)]
pub struct Benchmark {
    pub queries: usize,
    pub positive_queries: usize,
    pub negative_queries: usize,
    pub lexical_top1: usize,
    pub semantic_top1: usize,
    pub lexical_hit_at3: usize,
    pub semantic_hit_at3: usize,
    pub lexical_negative_abstentions: usize,
    pub semantic_negative_abstentions: usize,
}

pub fn benchmark<E: Embed>(backend: &E, threshold: f64) -> Result<Benchmark> {
    // Authored smoke fixture, not held-out or proof of semantic superiority.
    let docs = [
        "Freedom from attachment and letting go of possessions",
        "Integrating the shadow and acknowledging disowned traits",
        "Creative imagination and novel possibilities beyond convention",
        "A river flows through a mountain valley",
        "Cooperation between neighbors and shared responsibilities",
        "Configuring a network switch and routing packets",
    ];
    let rows = docs.iter().map(|input| serde_json::json!({
        "exchange":{"mode":"chat","input":input,"output":"synthetic fixture"},"perspectives":[]
    }).to_string()).collect::<Vec<_>>().join("\n");
    let j = Journal::from_bytes("authored-synthetic",rows.as_bytes())?;
    let cases = [
        ("Nonattachment to material things",Some(1)),
        ("Accepting hidden aspects of oneself",Some(2)),
        ("Creative imagination",Some(3)),
        ("Mountain river",Some(4)),
        ("Neighbors working together",Some(5)),
        ("How does a network switch work?",Some(6)),
        ("Banana pudding recipe",None),
        ("Lunar orbital period",None),
        ("Piano tuning frequencies",None),
    ];
    let mut m = Benchmark { queries:cases.len(),positive_queries:0,negative_queries:0,
        lexical_top1:0,semantic_top1:0,lexical_hit_at3:0,semantic_hit_at3:0,
        lexical_negative_abstentions:0,semantic_negative_abstentions:0 };
    for (query,target) in cases {
        let c = compare(backend,&j,"1,2,3,4,5,6",query,threshold)?;
        if let Some(id)=target {
            m.positive_queries+=1;
            m.lexical_top1+=usize::from(c.lexical.first()==Some(&id));
            m.semantic_top1+=usize::from(c.semantic.first().map(|h|h.line)==Some(id));
            m.lexical_hit_at3+=usize::from(c.lexical.iter().take(3).any(|n|*n==id));
            m.semantic_hit_at3+=usize::from(c.semantic.iter().take(3).any(|h|h.line==id));
        } else {
            m.negative_queries+=1;
            m.lexical_negative_abstentions+=usize::from(c.lexical.is_empty());
            m.semantic_negative_abstentions+=usize::from(c.semantic.is_empty());
        }
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Mock { inputs: RefCell<Vec<String>>, vectors: Vec<Vec<f64>> }
    impl Embed for Mock {
        fn embed(&self, inputs: &[&str]) -> Result<Vec<Vec<f64>>> {
            *self.inputs.borrow_mut()=inputs.iter().map(|s|s.to_string()).collect();
            Ok(self.vectors.clone())
        }
    }
    fn fixture() -> Journal {
        let rows=[("chat","river freedom","generated secret"),("dream","dream secret","fiction"),("flow","letting go","generated"),("chat","unselected secret","generated")];
        let text=rows.iter().map(|(mode,input,output)|serde_json::json!({"exchange":{"mode":mode,"input":input,"output":output},"perspectives":[]}).to_string()).collect::<Vec<_>>().join("\n");
        Journal::from_bytes("fixture",text.as_bytes()).unwrap()
    }
    fn mock(v:Vec<Vec<f64>>)->Mock { Mock{inputs:RefCell::new(vec![]),vectors:v} }
    #[test]
    fn semantic_scope_and_lexical_baseline() {
        let m=mock(vec![vec![1.,0.],vec![0.,1.],vec![1.,0.]]);
        let c=compare(&m,&fixture(),"1,3","river",0.5).unwrap();
        assert_eq!(c.semantic[0].line,3);
        assert_eq!(c.lexical,vec![1]);
        assert_eq!(*m.inputs.borrow(),vec!["river","river freedom","letting go"]);
    }
    #[test]
    fn invalid_selection_never_calls_provider() {
        let m=mock(vec![]);
        for ids in ["","0","2","1,1","99"] { assert!(compare(&m,&fixture(),ids,"river",0.5).is_err()); }
        assert!(compare(&m,&fixture(),"1","river",f64::NAN).is_err());
        assert!(m.inputs.borrow().is_empty());
    }
    #[test]
    fn vectors_fail_closed() {
        for vectors in [vec![vec![1.]],vec![vec![1.],vec![0.]],vec![vec![1.],vec![1.,2.]],vec![vec![1.],vec![f64::INFINITY]]] {
            assert!(compare(&mock(vectors),&fixture(),"1","river",0.5).is_err());
        }
    }
    #[test]
    fn deterministic_ties_and_abstention() {
        let m=mock(vec![vec![1.,0.],vec![1.,0.],vec![1.,0.]]);
        let c=compare(&m,&fixture(),"3,1","query",0.5).unwrap();
        assert_eq!(c.semantic.iter().map(|h|h.line).collect::<Vec<_>>(),vec![1,3]);
        let m=mock(vec![vec![1.,0.],vec![0.,1.]]);
        assert!(compare(&m,&fixture(),"1","query",0.5).unwrap().semantic.is_empty());
        assert!(LocalEmbed::new("example:cloud").is_err());
    }
    #[test]
    fn benchmark_counts_positive_and_negative_cases() {
        struct Constant;
        impl Embed for Constant {
            fn embed(&self,inputs:&[&str])->Result<Vec<Vec<f64>>> { Ok(vec![vec![1.,0.];inputs.len()]) }
        }
        let b=benchmark(&Constant,0.5).unwrap();
        assert_eq!((b.queries,b.positive_queries,b.negative_queries),(9,6,3));
        assert_eq!(b.semantic_top1,1);
        assert_eq!(b.semantic_hit_at3,3);
        assert_eq!(b.semantic_negative_abstentions,0);
    }
}
