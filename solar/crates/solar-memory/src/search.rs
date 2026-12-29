use std::collections::BTreeMap;

use crate::entry::{MemoryKey, MemoryLevel};
use crate::store::MemoryStore;

pub trait Embedder: core::fmt::Debug + Send + Sync {
    fn embed(&self, text: &str) -> Vec<f32>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub level: MemoryLevel,
    pub key: MemoryKey,
    pub score: f32,
}

#[must_use]
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

fn tokens(text: &str) -> BTreeMap<String, u32> {
    let mut map = BTreeMap::new();
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1)
    {
        let slot = map.entry(word.to_lowercase()).or_insert(0u32);
        *slot = slot.saturating_add(1);
    }
    map
}

impl MemoryStore {
    #[must_use]
    pub fn search(&self, query: &str, limit: usize, embedder: Option<&dyn Embedder>) -> Vec<Hit> {
        let wanted = tokens(query);
        let query_vec = embedder.map(|e| e.embed(query));
        let mut hits: Vec<Hit> = self
            .current()
            .filter_map(|(level, key, text)| {
                let have = tokens(text.as_str());
                let lexical: u32 = wanted
                    .keys()
                    .map(|t| have.get(t).copied().unwrap_or(0))
                    .fold(0u32, u32::saturating_add);
                let semantic = match (embedder, &query_vec) {
                    (Some(e), Some(q)) => cosine(q, &e.embed(text.as_str())).max(0.0),
                    _ => 0.0,
                };
                let score = f32::from(u16::try_from(lexical).unwrap_or(u16::MAX)) + semantic;
                (score > 0.0).then(|| Hit {
                    level,
                    key: key.clone(),
                    score,
                })
            })
            .collect();
        hits.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.key.cmp(&b.key)));
        hits.truncate(limit.min(100));
        hits
    }
}
