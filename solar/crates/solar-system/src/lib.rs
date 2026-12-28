#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use solar_domain::{Clock, Entropy, SolarError, SolarResult};

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct OsEntropy;

impl Entropy for OsEntropy {
    fn fill(&self, buf: &mut [u8]) -> SolarResult<()> {
        getrandom::fill(buf)
            .map_err(|e| SolarError::crypto("solar.error.entropy").with_detail(e.to_string()))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn entropy_fills_and_differs() {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        OsEntropy.fill(&mut a).expect("fill");
        OsEntropy.fill(&mut b).expect("fill");
        assert_ne!(a, b);
    }

    #[test]
    fn clock_is_after_2025() {
        assert!(SystemClock.now_ms() > 1_735_000_000_000);
    }
}
