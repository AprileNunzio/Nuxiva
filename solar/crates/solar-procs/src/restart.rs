#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restart {
    attempts: u32,
    max_attempts: u32,
    base_ms: u64,
    cap_ms: u64,
}

impl Restart {
    #[must_use]
    pub const fn new(max_attempts: u32, base_ms: u64, cap_ms: u64) -> Self {
        Self {
            attempts: 0,
            max_attempts,
            base_ms,
            cap_ms,
        }
    }

    pub fn on_failure(&mut self) -> Option<u64> {
        if self.attempts >= self.max_attempts {
            return None;
        }
        let shift = self.attempts.min(32);
        let delay = self
            .base_ms
            .checked_shl(shift)
            .unwrap_or(self.cap_ms)
            .min(self.cap_ms);
        self.attempts = self.attempts.saturating_add(1);
        Some(delay)
    }

    pub const fn on_healthy(&mut self) {
        self.attempts = 0;
    }

    #[must_use]
    pub const fn gave_up(&self) -> bool {
        self.attempts >= self.max_attempts
    }
}
