use serde::{Deserialize, Serialize};

use crate::error::PilotResult;
use crate::sanitizer::sanitize_input;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UrgencyLevel {
    Low,
    Normal,
    High,
    Emergency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmbientEvent {
    pub source: String,
    pub summary: String,
    pub urgency: UrgencyLevel,
    pub relevance_score: u8,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProactivityDecision {
    SpeakNow,
    ShowWidgetOnly,
    Suppress,
}

#[derive(Debug, Clone)]
pub struct ProactivityArbiter {
    min_relevance: u8,
    cooldown_ms: u64,
    last_spoken_ms: u64,
    quiet_hours_active: bool,
}

impl ProactivityArbiter {
    #[must_use]
    pub fn new(min_relevance: u8, cooldown_ms: u64) -> Self {
        Self {
            min_relevance: min_relevance.min(100),
            cooldown_ms,
            last_spoken_ms: 0,
            quiet_hours_active: false,
        }
    }

    pub fn set_quiet_hours(&mut self, active: bool) {
        self.quiet_hours_active = active;
    }

    pub fn evaluate(&mut self, event: &AmbientEvent) -> PilotResult<ProactivityDecision> {
        let _ = sanitize_input(&event.source)?;
        let _ = sanitize_input(&event.summary)?;

        if event.urgency == UrgencyLevel::Emergency {
            self.last_spoken_ms = event.timestamp_ms;
            return Ok(ProactivityDecision::SpeakNow);
        }

        if event.relevance_score < self.min_relevance {
            return Ok(ProactivityDecision::Suppress);
        }

        if self.quiet_hours_active && event.urgency < UrgencyLevel::High {
            return Ok(ProactivityDecision::ShowWidgetOnly);
        }

        let elapsed = event.timestamp_ms.saturating_sub(self.last_spoken_ms);
        if self.last_spoken_ms > 0 && elapsed < self.cooldown_ms {
            return Ok(ProactivityDecision::ShowWidgetOnly);
        }

        if event.urgency >= UrgencyLevel::Normal {
            self.last_spoken_ms = event.timestamp_ms;
            return Ok(ProactivityDecision::SpeakNow);
        }

        Ok(ProactivityDecision::ShowWidgetOnly)
    }
}
