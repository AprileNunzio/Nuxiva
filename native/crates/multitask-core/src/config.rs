use serde::{Deserialize, Serialize};

use crate::error::{SplitError, SplitResult};

pub const MAX_INPUT_BYTES: usize = 4000;
pub const MAX_TASK_BYTES: usize = 600;
pub const HARD_MAX_TASKS: usize = 12;
pub const BPS: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub max_tasks: usize,
    pub grounding_bps: u32,
    pub coverage_bps: u32,
    pub gate_bps: u32,
    pub connector_bps: u32,
    pub warmup: u32,
    pub probe_tokens: usize,
    pub long_tokens: usize,
    pub side_tokens: usize,
    pub lexicon_cap: usize,
    pub max_gap_tokens: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_tasks: 6,
            grounding_bps: 8_000,
            coverage_bps: 5_500,
            gate_bps: 3_500,
            connector_bps: 5_000,
            warmup: 40,
            probe_tokens: 6,
            long_tokens: 18,
            side_tokens: 2,
            lexicon_cap: 128,
            max_gap_tokens: 3,
        }
    }
}

impl Config {
    pub fn from_json(raw: &str) -> SplitResult<Self> {
        let config: Self = if raw.trim().is_empty() {
            Self::default()
        } else {
            serde_json::from_str(raw).map_err(|_| SplitError::InvalidConfig)?
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> SplitResult<()> {
        let bps = [
            self.grounding_bps,
            self.coverage_bps,
            self.gate_bps,
            self.connector_bps,
        ];
        let sane = (2..=HARD_MAX_TASKS).contains(&self.max_tasks)
            && bps.iter().all(|value| (1..=BPS).contains(value))
            && (2..=64).contains(&self.probe_tokens)
            && self.long_tokens >= self.probe_tokens
            && self.long_tokens <= 512
            && (1..=8).contains(&self.side_tokens)
            && (8..=4096).contains(&self.lexicon_cap)
            && (1..=8).contains(&self.max_gap_tokens)
            && self.warmup <= 100_000;
        if sane {
            Ok(())
        } else {
            Err(SplitError::InvalidConfig)
        }
    }
}
