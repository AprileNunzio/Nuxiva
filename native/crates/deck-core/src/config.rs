use serde::{Deserialize, Serialize};

use crate::error::{DeckError, DeckResult};

pub const BPS: u32 = 10_000;
pub const MAX_SURFACES: usize = 64;
pub const MAX_ENTITIES: usize = 32;
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub entity_bps: u32,
    pub category_bps: u32,
    pub pair_bps: u32,
    pub fresh_ms: u64,
    pub stale_ms: u64,
    pub stale_floor_bps: u32,
    pub engaged_ms: u64,
    pub max_split: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            entity_bps: 6_500,
            category_bps: 3_000,
            pair_bps: 4_500,
            fresh_ms: 90_000,
            stale_ms: 600_000,
            stale_floor_bps: 3_500,
            engaged_ms: 20_000,
            max_split: 3,
        }
    }
}

impl Config {
    pub fn from_json(raw: &str) -> DeckResult<Self> {
        let config: Self = if raw.trim().is_empty() {
            Self::default()
        } else {
            serde_json::from_str(raw).map_err(|_| DeckError::InvalidConfig)?
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> DeckResult<()> {
        let bps = [
            self.entity_bps,
            self.category_bps,
            self.pair_bps,
            self.stale_floor_bps,
        ];
        let sane = bps.iter().all(|value| (1..=BPS).contains(value))
            && self.fresh_ms < self.stale_ms
            && self.stale_ms <= 86_400_000
            && self.engaged_ms <= 3_600_000
            && (1..=6).contains(&self.max_split);
        if sane {
            Ok(())
        } else {
            Err(DeckError::InvalidConfig)
        }
    }
}
