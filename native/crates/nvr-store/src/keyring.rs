use std::collections::BTreeMap;

use crate::error::{StoreError, StoreResult};

#[must_use]
pub fn valid_day(day: &str) -> bool {
    day.len() == 10
        && day.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

#[derive(Debug, Clone, Default)]
pub struct KeyRing {
    keys: BTreeMap<String, [u8; 32]>,
    erased: Vec<String>,
}

impl KeyRing {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn install(&mut self, day: &str, key: [u8; 32]) -> StoreResult<()> {
        if !valid_day(day) {
            return Err(StoreError::Day);
        }
        if self.erased.iter().any(|d| d == day) {
            return Err(StoreError::KeyErased);
        }
        self.keys.insert(day.to_owned(), key);
        Ok(())
    }

    pub fn key(&self, day: &str) -> StoreResult<&[u8; 32]> {
        self.keys.get(day).ok_or(StoreError::KeyErased)
    }

    #[must_use]
    pub fn days(&self) -> Vec<String> {
        self.keys.keys().cloned().collect()
    }

    pub fn erase(&mut self, day: &str) -> bool {
        let removed = self.keys.remove(day).map(|mut k| k.fill(0)).is_some();
        if removed {
            self.erased.push(day.to_owned());
        }
        removed
    }
}
