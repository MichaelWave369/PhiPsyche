//! Read-only, deterministic lexical discovery over staged user inputs.
//! No model calls, persistence, or automatic selection.
use crate::{Journal, Mode, Result, MAX_INPUT};
use std::collections::{BTreeMap, BTreeSet};

const LIMIT: usize = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Association {
    pub line: usize,
    pub score: u64,
    pub terms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub left: usize,
    pub right: usize,
    pub score: u64,
    pub terms: Vec<String>,
}

fn terms(text: &str) -> BTreeSet<String> {
    const STOP: &[&str] = &["the","and","that","this","with","from","have","what","when","where","which","would","could","should","about","there","their","they","them","your","you","our","are","was","were","been","being","but","for","not","into","how","can","will","does","did","some","more","than","then","just","like","also","very"];
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| (3..=48).contains(&t.chars().count()))
        .map(str::to_lowercase)
        .filter(|t| !STOP.contains(&t.as_str()))
        .collect()
}

pub struct Garden {
    docs: BTreeMap<usize, BTreeSet<String>>,
    weights: BTreeMap<String, u64>,
}

impl Garden {
    pub fn new(journal: &Journal) -> Self {
        // Only human-side text from non-dream records, never generated output,
        // council drafts, or nested source excerpts.
        let docs: BTreeMap<_, _> = journal.entries()
            .filter(|(_, r)| r.exchange.mode != Mode::Dream)
            .map(|(line, r)| (line, terms(&r.exchange.input)))
            .collect();
        let mut counts = BTreeMap::<String, u64>::new();
        for doc in docs.values() {
            for term in doc { *counts.entry(term.clone()).or_default() += 1; }
        }
        let n = docs.len() as u64;
        let weights = counts.into_iter().map(|(term, df)| (term, 1 + n / df)).collect();
        Self { docs, weights }
    }

    fn overlap(&self, a: &BTreeSet<String>, b: &BTreeSet<String>) -> (u64, Vec<String>) {
        let mut shared: Vec<_> = a.intersection(b).cloned().collect();
        shared.sort_by(|a, b| self.weights[b].cmp(&self.weights[a]).then_with(|| a.cmp(b)));
        let score = shared.iter().map(|t| self.weights[t]).sum();
        (score, shared)
    }

    pub fn discover(&self, query: &str) -> Result<Vec<Association>> {
        if query.trim().is_empty() || query.len() > MAX_INPUT { return Err("query must contain 1–8192 UTF-8 bytes".into()); }
        let q = terms(query);
        let mut hits: Vec<_> = self.docs.iter().filter_map(|(&line, doc)| {
            let (score, terms) = self.overlap(&q, doc);
            (score > 0).then_some(Association { line, score, terms })
        }).collect();
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.line.cmp(&b.line)));
        hits.truncate(LIMIT);
        Ok(hits)
    }

    pub fn related(&self, line: usize) -> Result<Vec<Association>> {
        let source = self.docs.get(&line).ok_or("line is missing or is a fictional dream")?;
        let mut hits: Vec<_> = self.docs.iter().filter(|(&id, _)| id != line).filter_map(|(&id, doc)| {
            let (score, terms) = self.overlap(source, doc);
            (score > 0).then_some(Association { line: id, score, terms })
        }).collect();
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.line.cmp(&b.line)));
        hits.truncate(LIMIT);
        Ok(hits)
    }

    pub fn links(&self) -> Vec<Link> {
        let docs: Vec<_> = self.docs.iter().collect();
        let mut links = Vec::new();
        for (i, (&left, a)) in docs.iter().copied().enumerate() {
            for (&right, b) in docs.iter().copied().skip(i + 1) {
                let (score, terms) = self.overlap(a, b);
                if score > 0 { links.push(Link { left, right, score, terms }); }
            }
        }
        links.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.left.cmp(&b.left)).then_with(|| a.right.cmp(&b.right)));
        links.truncate(LIMIT);
        links
    }

    pub fn themes(&self) -> Vec<(String, usize)> {
        let mut counts = BTreeMap::<String, usize>::new();
        for doc in self.docs.values() {
            for term in doc { *counts.entry(term.clone()).or_default() += 1; }
        }
        let mut recurring: Vec<_> = counts.into_iter().filter(|(_, n)| *n >= 2).collect();
        recurring.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        recurring.truncate(LIMIT);
        recurring
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Journal {
        let rows = [
            ("chat", "River freedom freedom", "secret generated token"),
            ("depth", "river shadow", "freedom"),
            ("flow", "freedom awareness", "shadow"),
            ("dream", "river freedom awareness", "fiction"),
            ("chat", "mountain silence", "river"),
        ];
        let text = rows.iter().map(|(mode, input, output)| serde_json::json!({
            "exchange": {"mode": mode, "input": input, "output": output}, "perspectives": []
        }).to_string()).collect::<Vec<_>>().join("\n");
        Journal::from_bytes("fixture", text.as_bytes()).unwrap()
    }

    #[test]
    fn discovery_is_ranked_explainable_and_case_insensitive() {
        let j = fixture();
        let garden = Garden::new(&j);
        let hits = garden.discover("RIVER freedom").unwrap();
        assert_eq!(hits.iter().map(|h| h.line).collect::<Vec<_>>(), vec![1,2,3]);
        assert_eq!(hits[0].terms, vec!["freedom", "river"]);
        assert_eq!(hits[0].score, 6);
        assert_eq!(garden.discover("river river").unwrap(), garden.discover("river").unwrap());
    }

    #[test]
    fn excludes_generated_content_and_dreams() {
        let garden = Garden::new(&fixture());
        assert!(garden.discover("secret generated token").unwrap().is_empty());
        assert!(garden.discover("the and what").unwrap().is_empty());
        assert!(garden.discover("unrelated").unwrap().is_empty());
        assert!(garden.related(4).is_err());
        assert!(garden.related(99).is_err());
        assert!(garden.discover("").is_err());
    }

    #[test]
    fn related_and_links_are_deterministic_without_self_edges() {
        let garden = Garden::new(&fixture());
        assert_eq!(garden.related(1).unwrap().iter().map(|h| h.line).collect::<Vec<_>>(), vec![2,3]);
        let links = garden.links();
        assert_eq!(links.iter().map(|l| (l.left,l.right)).collect::<Vec<_>>(), vec![(1,2),(1,3)]);
        assert_eq!(garden.themes(), vec![("freedom".to_owned(),2),("river".to_owned(),2)]);
    }

    #[test]
    fn rare_terms_rank_higher_and_results_are_bounded() {
        let rows = (0..12).map(|i| {
            let input = if i == 11 { "river prism" } else { "river" };
            serde_json::json!({"exchange":{"mode":"chat","input":input,"output":"ok"},"perspectives":[]}).to_string()
        }).collect::<Vec<_>>().join("\n");
        let j = Journal::from_bytes("fixture", rows.as_bytes()).unwrap();
        let garden = Garden::new(&j);
        let hits = garden.discover("river prism").unwrap();
        assert_eq!(hits.len(), 9);
        assert_eq!(hits[0].line, 12);
        assert_eq!(hits[1].line, 1);
        assert_eq!(garden.links().len(), 9);
    }
}
