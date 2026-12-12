#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    base_ms: u64,
    cap_ms: u64,
    failures: u32,
}

impl Backoff {
    #[must_use]
    pub const fn new(base_ms: u64, cap_ms: u64) -> Self {
        Self {
            base_ms,
            cap_ms,
            failures: 0,
        }
    }

    pub fn next_delay_ms(&mut self) -> u64 {
        let shift = self.failures.min(20);
        self.failures = self.failures.saturating_add(1);
        self.base_ms.saturating_mul(1u64 << shift).min(self.cap_ms)
    }

    pub fn reset(&mut self) {
        self.failures = 0;
    }

    #[must_use]
    pub const fn failures(&self) -> u32 {
        self.failures
    }
}
