use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::SolarResult;
use crate::ports::{Clock, Entropy};

#[derive(Debug, Default)]
pub struct FixedClock(AtomicU64);

impl FixedClock {
    #[must_use]
    pub const fn new(ms: u64) -> Self {
        Self(AtomicU64::new(ms))
    }

    pub fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Default)]
pub struct CounterEntropy(AtomicU64);

impl Entropy for CounterEntropy {
    fn fill(&self, buf: &mut [u8]) -> SolarResult<()> {
        let mut state = self.0.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        for byte in buf.iter_mut() {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            *byte = state.to_le_bytes()[4];
        }
        Ok(())
    }
}
