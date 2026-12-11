use std::collections::BTreeSet;

use crate::error::{RegistryError, RegistryResult};
use crate::registry::Hit;
use crate::search::Index;

pub const MAX_LEXICAL_DOCS: usize = 4096;
pub const MAX_LEXICAL_TEXT_BYTES: usize = 4096;
pub const MAX_LEXICAL_ID_BYTES: usize = 96;
pub const MAX_LEXICAL_QUERY_BYTES: usize = 512;
pub const MAX_LEXICAL_RESULTS: usize = 16;
const NAME_BONUS: f64 = 8.0;
const SUFFIXES: [&str; 16] = [
    "zioni", "zione", "mente", "ando", "endo", "ing", "are", "ere", "ire", "es", "ed", "s", "i",
    "e", "a", "o",
];

#[must_use]
pub fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1)
        .map(|w| root(&w.to_lowercase()))
        .collect()
}

fn root(word: &str) -> String {
    for suffix in SUFFIXES {
        if let Some(stem) = word.strip_suffix(suffix) {
            if stem.chars().count() >= 4 {
                return stem.to_owned();
            }
        }
    }
    word.to_owned()
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_LEXICAL_ID_BYTES
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

#[derive(Debug, Clone, Default)]
pub struct Lexicon {
    index: Index,
}

impl Lexicon {
    pub fn build(entries: &[(String, String)]) -> RegistryResult<Self> {
        if entries.len() > MAX_LEXICAL_DOCS {
            return Err(RegistryError::TooLarge);
        }
        let mut seen = BTreeSet::new();
        for (id, text) in entries {
            if !valid_id(id) || text.len() > MAX_LEXICAL_TEXT_BYTES {
                return Err(RegistryError::Invalid("lexical.entry"));
            }
            if !seen.insert(id.as_str()) {
                return Err(RegistryError::Duplicate(id.clone()));
            }
        }
        let index = Index::from_words(entries.iter().map(|(id, text)| {
            let mut all = words(&id.replace(['_', '.', '-'], " "));
            all.extend(words(text));
            (id.clone(), all)
        }));
        Ok(Self { index })
    }

    pub fn rank(&self, query: &str, limit: usize) -> RegistryResult<Vec<Hit>> {
        if query.len() > MAX_LEXICAL_QUERY_BYTES {
            return Err(RegistryError::TooLarge);
        }
        let terms: BTreeSet<String> = words(query).into_iter().collect();
        let allowed: BTreeSet<&str> = self.index.ids().collect();
        let lowered = query.to_lowercase();
        let mut hits: Vec<Hit> = self
            .index
            .score_terms(&terms, &allowed)
            .into_iter()
            .map(|(id, score)| {
                let bonus = if lowered.contains(id.as_str()) {
                    NAME_BONUS
                } else {
                    0.0
                };
                Hit {
                    id,
                    score: score + bonus,
                }
            })
            .collect();
        hits.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
        hits.truncate(limit.min(MAX_LEXICAL_RESULTS));
        Ok(hits)
    }
}
