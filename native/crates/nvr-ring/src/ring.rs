use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RingConfig {
    pub max_ms: u64,
    pub max_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub start_ms: u64,
    pub duration_ms: u32,
    pub bytes: u64,
}

impl Entry {
    #[must_use]
    pub fn end_ms(&self) -> u64 {
        self.start_ms.saturating_add(u64::from(self.duration_ms))
    }
}

#[derive(Debug, Clone)]
pub struct Ring {
    config: RingConfig,
    items: VecDeque<Entry>,
    bytes: u64,
}

impl Ring {
    #[must_use]
    pub const fn new(config: RingConfig) -> Self {
        Self {
            config,
            items: VecDeque::new(),
            bytes: 0,
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn push(&mut self, entry: Entry) -> Vec<Entry> {
        self.bytes = self.bytes.saturating_add(entry.bytes);
        self.items.push_back(entry);
        let mut dropped = Vec::new();
        loop {
            let newest = self.items.back().map_or(0, Entry::end_ms);
            let over = match self.items.front() {
                Some(first) => {
                    self.items.len() > 1
                        && (newest.saturating_sub(first.start_ms) > self.config.max_ms
                            || self.bytes > self.config.max_bytes)
                }
                None => false,
            };
            if !over {
                break;
            }
            if let Some(old) = self.items.pop_front() {
                self.bytes = self.bytes.saturating_sub(old.bytes);
                dropped.push(old);
            }
        }
        dropped
    }

    #[must_use]
    pub fn since(&self, from_ms: u64) -> Vec<Entry> {
        self.items
            .iter()
            .filter(|e| e.end_ms() > from_ms)
            .cloned()
            .collect()
    }
}
