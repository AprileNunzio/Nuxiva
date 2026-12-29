#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observation {
    Message,
    BadSignature,
    UndeclaredCapability,
    ClockSkewMs(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Flood,
    RepeatedBadSignature,
    UndeclaredCapability,
    ClockIncoherent,
}

impl Reason {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Flood => "solar.quarantine.flood",
            Self::RepeatedBadSignature => "solar.quarantine.bad_signature",
            Self::UndeclaredCapability => "solar.quarantine.undeclared",
            Self::ClockIncoherent => "solar.quarantine.clock",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Thresholds {
    pub window_ms: u64,
    pub max_messages: u32,
    pub max_bad_signatures: u32,
    pub max_skew_ms: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct AnomalyMonitor {
    thresholds: Thresholds,
    window_start: u64,
    messages: u32,
    bad_signatures: u32,
}

impl AnomalyMonitor {
    #[must_use]
    pub const fn new(thresholds: Thresholds, now_ms: u64) -> Self {
        Self {
            thresholds,
            window_start: now_ms,
            messages: 0,
            bad_signatures: 0,
        }
    }

    pub fn observe(&mut self, observation: Observation, now_ms: u64) -> Option<Reason> {
        if now_ms.saturating_sub(self.window_start) >= self.thresholds.window_ms {
            self.window_start = now_ms;
            self.messages = 0;
            self.bad_signatures = 0;
        }
        match observation {
            Observation::Message => {
                self.messages = self.messages.saturating_add(1);
                (self.messages > self.thresholds.max_messages).then_some(Reason::Flood)
            }
            Observation::BadSignature => {
                self.bad_signatures = self.bad_signatures.saturating_add(1);
                (self.bad_signatures > self.thresholds.max_bad_signatures)
                    .then_some(Reason::RepeatedBadSignature)
            }
            Observation::UndeclaredCapability => Some(Reason::UndeclaredCapability),
            Observation::ClockSkewMs(skew) => {
                (skew > self.thresholds.max_skew_ms).then_some(Reason::ClockIncoherent)
            }
        }
    }
}
