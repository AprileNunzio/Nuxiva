use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::component::Component;
use crate::error::{HarnessError, HarnessResult};
use crate::screen::{name_ok, screen_text};

pub const MAX_NAME: usize = 64;
pub const MAX_CONTENT: usize = 16 * 1024;
pub const MAX_ENTRIES_PER_COMPONENT: usize = 32;
pub const MAX_TOTAL_BYTES: usize = 256 * 1024;
pub const MAX_DOCUMENT_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Harness {
    entries: BTreeMap<Component, BTreeMap<String, String>>,
}

impl Harness {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn get(&self, component: Component, name: &str) -> Option<&str> {
        self.entries.get(&component)?.get(name).map(String::as_str)
    }

    pub fn entries(&self) -> impl Iterator<Item = (Component, &str, &str)> {
        self.entries
            .iter()
            .flat_map(|(c, map)| map.iter().map(move |(n, v)| (*c, n.as_str(), v.as_str())))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.values().map(BTreeMap::len).sum()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.entries().fold(0usize, |acc, (_, n, v)| {
            acc.saturating_add(n.len()).saturating_add(v.len())
        })
    }

    pub fn set(&mut self, component: Component, name: &str, content: &str) -> HarnessResult<()> {
        if !name_ok(name) {
            return Err(HarnessError::InvalidName);
        }
        if content.trim().is_empty() {
            return Err(HarnessError::EmptyContent);
        }
        if content.len() > MAX_CONTENT {
            return Err(HarnessError::TooLarge("entry content"));
        }
        screen_text(content)?;
        let map = self.entries.entry(component).or_default();
        let existing = map
            .get(name)
            .map_or(0, |old| old.len().saturating_add(name.len()));
        if !map.contains_key(name) && map.len() >= MAX_ENTRIES_PER_COMPONENT {
            return Err(HarnessError::TooMany("entries in component"));
        }
        let projected = self
            .total_bytes()
            .saturating_sub(existing)
            .saturating_add(name.len())
            .saturating_add(content.len());
        if projected > MAX_TOTAL_BYTES {
            return Err(HarnessError::TooLarge("harness"));
        }
        self.entries
            .entry(component)
            .or_default()
            .insert(name.to_owned(), content.to_owned());
        Ok(())
    }

    pub fn remove(&mut self, component: Component, name: &str) -> HarnessResult<()> {
        let map = self
            .entries
            .get_mut(&component)
            .ok_or(HarnessError::MissingEntry)?;
        map.remove(name).ok_or(HarnessError::MissingEntry)?;
        if map.is_empty() {
            self.entries.remove(&component);
        }
        Ok(())
    }

    #[must_use]
    pub fn fingerprint(&self) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"harness-core/v1");
        for (component, name, content) in self.entries() {
            for part in [
                component.as_str().as_bytes(),
                name.as_bytes(),
                content.as_bytes(),
            ] {
                hasher.update(&u64::try_from(part.len()).unwrap_or(u64::MAX).to_le_bytes());
                hasher.update(part);
            }
        }
        hasher.finalize().to_hex().to_string()
    }

    pub fn to_json(&self) -> HarnessResult<String> {
        serde_json::to_string(self).map_err(|_| HarnessError::Parse)
    }

    pub fn from_json(bytes: &[u8]) -> HarnessResult<Self> {
        if bytes.len() > MAX_DOCUMENT_BYTES {
            return Err(HarnessError::TooLarge("document"));
        }
        let parsed: Self = serde_json::from_slice(bytes).map_err(|_| HarnessError::Parse)?;
        let mut rebuilt = Self::new();
        for (component, name, content) in parsed.entries() {
            rebuilt.set(component, name, content)?;
        }
        Ok(rebuilt)
    }
}
