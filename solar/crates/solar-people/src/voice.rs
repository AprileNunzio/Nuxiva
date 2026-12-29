use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceTrust {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceMatch {
    pub person: String,
    pub confidence_permille: u16,
    pub replay_suspected: bool,
    pub synthetic_suspected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Identity {
    Person { person: String, trust: VoiceTrust },
    Guest,
}

#[derive(Debug, Clone, Copy)]
pub struct VoiceThresholds {
    pub high_permille: u16,
    pub medium_permille: u16,
    pub margin_permille: u16,
}

impl VoiceThresholds {
    #[must_use]
    pub const fn conservative() -> Self {
        Self {
            high_permille: 950,
            medium_permille: 880,
            margin_permille: 40,
        }
    }
}

#[must_use]
pub fn identify(matches: &[VoiceMatch], thresholds: VoiceThresholds) -> Identity {
    let mut ranked: Vec<&VoiceMatch> = matches
        .iter()
        .filter(|m| !m.replay_suspected && !m.synthetic_suspected)
        .collect();
    ranked.sort_by_key(|m| core::cmp::Reverse(m.confidence_permille));
    let Some(best) = ranked.first() else {
        return Identity::Guest;
    };
    if let Some(second) = ranked.get(1) {
        let gap = best
            .confidence_permille
            .saturating_sub(second.confidence_permille);
        if gap < thresholds.margin_permille {
            return Identity::Guest;
        }
    }
    let trust = if best.confidence_permille >= thresholds.high_permille {
        VoiceTrust::High
    } else if best.confidence_permille >= thresholds.medium_permille {
        VoiceTrust::Medium
    } else {
        return Identity::Guest;
    };
    Identity::Person {
        person: best.person.clone(),
        trust,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lockout {
    failures: u8,
    locked_until_ms: u64,
}

const MAX_FAILURES: u8 = 3;
const LOCK_MS: u64 = 300_000;

impl Default for Lockout {
    fn default() -> Self {
        Self::new()
    }
}

impl Lockout {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            failures: 0,
            locked_until_ms: 0,
        }
    }

    pub fn check(&self, now_ms: u64) -> SolarResult<()> {
        if now_ms < self.locked_until_ms {
            Err(SolarError::denied("solar.error.people.locked"))
        } else {
            Ok(())
        }
    }

    pub fn record_failure(&mut self, now_ms: u64) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= MAX_FAILURES {
            self.locked_until_ms = now_ms.saturating_add(LOCK_MS);
            self.failures = 0;
        }
    }

    pub fn record_success(&mut self) {
        self.failures = 0;
    }
}
