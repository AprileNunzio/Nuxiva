use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::attempt::Attempt;
use crate::error::{ReplanError, ReplanResult};

pub const MAX_REPLANS: u8 = 2;
pub const MAX_SAME_FAMILY: u8 = 2;
pub const MAX_TRACKED: usize = 64;
pub const MAX_STATE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    NeedsHuman,
    Budget,
    Repeat,
}

impl Reason {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::NeedsHuman => "needs_human",
            Self::Budget => "budget",
            Self::Repeat => "repeat",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Replan { exclude: Vec<String> },
    Escalate(Reason),
    Stop(Reason),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tracker {
    replans: u8,
    seen: BTreeMap<String, u8>,
    excluded: BTreeSet<String>,
}

impl Default for Tracker {
    fn default() -> Self {
        Self::new()
    }
}

impl Tracker {
    #[must_use]
    pub fn new() -> Self {
        Self {
            replans: 0,
            seen: BTreeMap::new(),
            excluded: BTreeSet::new(),
        }
    }

    #[must_use]
    pub fn replans(&self) -> u8 {
        self.replans
    }

    #[must_use]
    pub fn excluded(&self) -> Vec<String> {
        self.excluded.iter().cloned().collect()
    }

    pub fn observe(&mut self, attempts: &[Attempt]) -> Option<Decision> {
        if attempts.is_empty() {
            return None;
        }
        if attempts.iter().any(|a| a.kind.needs_human()) {
            return Some(Decision::Escalate(Reason::NeedsHuman));
        }
        if self.replans >= MAX_REPLANS {
            return Some(Decision::Stop(Reason::Budget));
        }
        let mut repeated = false;
        for attempt in attempts {
            let fingerprint = attempt.fingerprint();
            if !self.seen.contains_key(&fingerprint) && self.seen.len() >= MAX_TRACKED {
                return Some(Decision::Stop(Reason::Budget));
            }
            let count = self.seen.entry(fingerprint).or_insert(0);
            *count = count.saturating_add(1);
            if *count > MAX_SAME_FAMILY {
                repeated = true;
            } else if *count == MAX_SAME_FAMILY {
                self.excluded.insert(attempt.capability.clone());
            }
        }
        if repeated {
            return Some(Decision::Escalate(Reason::Repeat));
        }
        self.replans = self.replans.saturating_add(1);
        Some(Decision::Replan {
            exclude: self.excluded(),
        })
    }

    pub fn to_json(&self) -> ReplanResult<String> {
        Ok(serde_json::to_string(self)?)
    }

    pub fn from_json(text: &str) -> ReplanResult<Self> {
        if text.len() > MAX_STATE_BYTES {
            return Err(ReplanError::Invalid("size"));
        }
        let tracker: Self = serde_json::from_str(text)?;
        if tracker.replans > MAX_REPLANS
            || tracker.seen.len() > MAX_TRACKED
            || tracker.excluded.len() > MAX_TRACKED
        {
            return Err(ReplanError::Invalid("state"));
        }
        Ok(tracker)
    }
}
