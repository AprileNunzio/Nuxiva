#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Breaker {
    failures: u32,
    opened_at_ms: Option<u64>,
    threshold: u32,
    cooldown_ms: u64,
}

impl Breaker {
    #[must_use]
    pub const fn new(threshold: u32, cooldown_ms: u64) -> Self {
        Self {
            failures: 0,
            opened_at_ms: None,
            threshold,
            cooldown_ms,
        }
    }

    #[must_use]
    pub fn available(&self, now_ms: u64) -> bool {
        self.opened_at_ms
            .is_none_or(|t| now_ms.saturating_sub(t) >= self.cooldown_ms)
    }

    pub fn success(&mut self) {
        self.failures = 0;
        self.opened_at_ms = None;
    }

    pub fn failure(&mut self, now_ms: u64) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= self.threshold {
            self.opened_at_ms = Some(now_ms);
        }
    }
}
