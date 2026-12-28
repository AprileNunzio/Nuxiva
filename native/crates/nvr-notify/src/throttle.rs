use std::collections::BTreeMap;

pub const MAX_KEYS: usize = 4096;

#[derive(Debug, Clone, Default)]
pub struct Throttle {
    last: BTreeMap<String, u64>,
}

impl Throttle {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn allow(&mut self, key: &str, now_ms: u64, cooldown_ms: u64) -> bool {
        if self.last.len() >= MAX_KEYS {
            self.last
                .retain(|_, t| now_ms.saturating_sub(*t) < cooldown_ms);
        }
        match self.last.get(key) {
            Some(t) if now_ms.saturating_sub(*t) < cooldown_ms => false,
            _ => {
                self.last.insert(key.to_owned(), now_ms);
                true
            }
        }
    }
}
