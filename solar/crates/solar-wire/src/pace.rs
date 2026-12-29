#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    Mains,
    Battery,
}

#[derive(Debug, Clone, Copy)]
pub struct Heartbeat {
    power: Power,
    idle_rounds: u32,
    missed: u32,
}

const MAX_MISSED: u32 = 3;

impl Heartbeat {
    #[must_use]
    pub const fn new(power: Power) -> Self {
        Self {
            power,
            idle_rounds: 0,
            missed: 0,
        }
    }

    #[must_use]
    pub const fn interval_ms(&self) -> u64 {
        let base: u64 = match self.power {
            Power::Mains => 5_000,
            Power::Battery => 60_000,
        };
        let steps = if self.idle_rounds > 4 {
            4
        } else {
            self.idle_rounds
        };
        base.saturating_mul(1u64 << steps)
    }

    pub const fn on_activity(&mut self) {
        self.idle_rounds = 0;
        self.missed = 0;
    }

    pub const fn on_quiet_round(&mut self) {
        self.idle_rounds = self.idle_rounds.saturating_add(1);
    }

    pub const fn on_missed(&mut self) -> bool {
        self.missed = self.missed.saturating_add(1);
        self.missed >= MAX_MISSED
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Bucket {
    capacity: u64,
    tokens: u64,
    rate_per_s: u64,
    last_ms: u64,
}

impl Bucket {
    #[must_use]
    pub const fn new(capacity: u64, rate_per_s: u64, now_ms: u64) -> Self {
        Self {
            capacity,
            tokens: capacity,
            rate_per_s,
            last_ms: now_ms,
        }
    }

    pub fn take(&mut self, amount: u64, now_ms: u64) -> bool {
        let elapsed = now_ms.saturating_sub(self.last_ms);
        let refill = elapsed
            .saturating_mul(self.rate_per_s)
            .checked_div(1000)
            .unwrap_or(0);
        self.tokens = self.tokens.saturating_add(refill).min(self.capacity);
        self.last_ms = now_ms;
        if self.tokens >= amount {
            self.tokens = self.tokens.saturating_sub(amount);
            true
        } else {
            false
        }
    }
}
