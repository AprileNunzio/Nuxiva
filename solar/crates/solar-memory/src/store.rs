use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::entry::{MAX_REVISIONS, MemoryKey, MemoryLevel, MemoryText, Revision};

const MAX_ENTRIES_PER_LEVEL: usize = 10_000;

#[derive(Serialize, Deserialize)]
struct Record {
    level: MemoryLevel,
    key: MemoryKey,
    revisions: Vec<Revision>,
}

#[derive(Serialize, Deserialize)]
struct Flat(Vec<Record>);

impl From<Flat> for MemoryStore {
    fn from(flat: Flat) -> Self {
        Self {
            entries: flat
                .0
                .into_iter()
                .map(|r| ((r.level, r.key), r.revisions))
                .collect(),
        }
    }
}

impl From<MemoryStore> for Flat {
    fn from(store: MemoryStore) -> Self {
        Self(
            store
                .entries
                .into_iter()
                .map(|((level, key), revisions)| Record {
                    level,
                    key,
                    revisions,
                })
                .collect(),
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Flat", into = "Flat")]
pub struct MemoryStore {
    entries: BTreeMap<(MemoryLevel, MemoryKey), Vec<Revision>>,
}

impl MemoryStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn count(&self, level: MemoryLevel) -> usize {
        self.entries.keys().filter(|(l, _)| *l == level).count()
    }

    pub fn put(
        &mut self,
        level: MemoryLevel,
        key: &MemoryKey,
        text: MemoryText,
        at_ms: u64,
    ) -> SolarResult<u32> {
        let slot = (level, key.clone());
        if !self.entries.contains_key(&slot) && self.count(level) >= MAX_ENTRIES_PER_LEVEL {
            return Err(SolarError::limit("solar.error.memory.too_many"));
        }
        let history = self.entries.entry(slot).or_default();
        let number = history.last().map_or(1, |r| r.number.saturating_add(1));
        history.push(Revision {
            number,
            at_ms,
            text,
        });
        if history.len() > MAX_REVISIONS {
            history.remove(0);
        }
        Ok(number)
    }

    #[must_use]
    pub fn get(&self, level: MemoryLevel, key: &MemoryKey) -> Option<&MemoryText> {
        self.entries
            .get(&(level, key.clone()))
            .and_then(|h| h.last())
            .map(|r| &r.text)
    }

    #[must_use]
    pub fn history(&self, level: MemoryLevel, key: &MemoryKey) -> &[Revision] {
        self.entries
            .get(&(level, key.clone()))
            .map_or(&[], Vec::as_slice)
    }

    pub fn revert(
        &mut self,
        level: MemoryLevel,
        key: &MemoryKey,
        to: u32,
        at_ms: u64,
    ) -> SolarResult<u32> {
        let text = self
            .history(level, key)
            .iter()
            .find(|r| r.number == to)
            .map(|r| r.text.clone())
            .ok_or_else(|| SolarError::not_found("solar.error.memory.revision"))?;
        self.put(level, key, text, at_ms)
    }

    pub fn forget(&mut self, level: MemoryLevel, key: &MemoryKey) -> SolarResult<()> {
        self.entries
            .remove(&(level, key.clone()))
            .map(|_| ())
            .ok_or_else(|| SolarError::not_found("solar.error.memory.unknown"))
    }

    pub(crate) fn current(&self) -> impl Iterator<Item = (MemoryLevel, &MemoryKey, &MemoryText)> {
        self.entries
            .iter()
            .filter_map(|((l, k), h)| h.last().map(|r| (*l, k, &r.text)))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
