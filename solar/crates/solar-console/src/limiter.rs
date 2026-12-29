use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};

const MAX_TRACKED: usize = 4096;

#[derive(Debug, Clone)]
pub struct AttemptLimiter {
    max: u32,
    window_ms: u64,
    seen: BTreeMap<String, (u64, u32)>,
}

impl AttemptLimiter {
    #[must_use]
    pub const fn new(max: u32, window_ms: u64) -> Self {
        Self {
            max,
            window_ms,
            seen: BTreeMap::new(),
        }
    }

    pub fn hit(&mut self, who: &str, now_ms: u64) -> SolarResult<()> {
        if self.seen.len() >= MAX_TRACKED && !self.seen.contains_key(who) {
            let window = self.window_ms;
            self.seen
                .retain(|_, (start, _)| now_ms.saturating_sub(*start) < window);
            if self.seen.len() >= MAX_TRACKED {
                return Err(SolarError::limit("solar.error.console.limiter_full"));
            }
        }
        let entry = self.seen.entry(who.to_owned()).or_insert((now_ms, 0));
        if now_ms.saturating_sub(entry.0) >= self.window_ms {
            *entry = (now_ms, 0);
        }
        entry.1 = entry.1.saturating_add(1);
        if entry.1 > self.max {
            Err(SolarError::limit("solar.error.console.rate_limited"))
        } else {
            Ok(())
        }
    }
}
