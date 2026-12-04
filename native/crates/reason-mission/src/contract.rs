use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::{MissionError, MissionResult};
use crate::scope::{MAX_PATH_BYTES, inside, normalize};

pub const MAX_CONTRACT_BYTES: usize = 16 * 1024;
pub const MAX_STEPS: u16 = 64;
pub const MAX_CRITERIA: usize = 16;
pub const MAX_SCOPES: usize = 16;
pub const MAX_EFFECTS: usize = 8;
pub const MAX_WALL_MS: u64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    Unverified,
    Verified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Criterion {
    pub capability: String,
    pub proof: Proof,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub max_steps: u16,
    pub wall_ms: u64,
    pub effects: Vec<String>,
    #[serde(default)]
    pub scope: Vec<String>,
    #[serde(default)]
    pub criteria: Vec<Criterion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub capability: String,
    pub effects: Vec<String>,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub capability: String,
    pub proof: Option<Proof>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Breach {
    TooManySteps,
    Effect(usize),
    Path(usize),
    Unreachable(usize),
}

impl Breach {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::TooManySteps => "steps",
            Self::Effect(_) => "effect",
            Self::Path(_) => "path",
            Self::Unreachable(_) => "unreachable",
        }
    }

    #[must_use]
    pub const fn index(&self) -> Option<usize> {
        match self {
            Self::TooManySteps => None,
            Self::Effect(i) | Self::Path(i) | Self::Unreachable(i) => Some(*i),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Met,
    Unmet(Vec<usize>),
}

fn name_ok(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text.bytes().all(|b| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || matches!(b, b'_' | b'.' | b'-' | b':' | b'/')
        })
}

impl Contract {
    pub fn parse(text: &str) -> MissionResult<Self> {
        if text.len() > MAX_CONTRACT_BYTES {
            return Err(MissionError::TooLarge);
        }
        let contract: Self = serde_json::from_str(text)?;
        contract.validate()?;
        Ok(contract)
    }

    pub fn validate(&self) -> MissionResult<()> {
        if self.max_steps == 0 || self.max_steps > MAX_STEPS {
            return Err(MissionError::Invalid("max_steps"));
        }
        if self.wall_ms == 0 || self.wall_ms > MAX_WALL_MS {
            return Err(MissionError::Invalid("wall_ms"));
        }
        if self.effects.len() > MAX_EFFECTS || !self.effects.iter().all(|e| name_ok(e)) {
            return Err(MissionError::Invalid("effects"));
        }
        if self.scope.len() > MAX_SCOPES || !self.scope.iter().all(|s| normalize(s).is_some()) {
            return Err(MissionError::Invalid("scope"));
        }
        if self.criteria.len() > MAX_CRITERIA
            || !self.criteria.iter().all(|c| name_ok(&c.capability))
        {
            return Err(MissionError::Invalid("criteria"));
        }
        let unique: BTreeSet<&str> = self
            .criteria
            .iter()
            .map(|c| c.capability.as_str())
            .collect();
        if unique.len() != self.criteria.len() {
            return Err(MissionError::Invalid("criteria"));
        }
        if self.scope.iter().any(|s| s.len() > MAX_PATH_BYTES) {
            return Err(MissionError::Invalid("scope"));
        }
        Ok(())
    }

    #[must_use]
    pub fn admit(&self, plan: &[Planned]) -> Option<Breach> {
        if plan.len() > usize::from(self.max_steps) {
            return Some(Breach::TooManySteps);
        }
        for (i, step) in plan.iter().enumerate() {
            if !step.effects.iter().all(|e| self.effects.contains(e)) {
                return Some(Breach::Effect(i));
            }
            if !step
                .paths
                .iter()
                .all(|p| self.scope.iter().any(|root| inside(p, root)))
            {
                return Some(Breach::Path(i));
            }
        }
        let planned: BTreeSet<&str> = plan.iter().map(|s| s.capability.as_str()).collect();
        self.criteria
            .iter()
            .position(|c| !planned.contains(c.capability.as_str()))
            .map(Breach::Unreachable)
    }

    #[must_use]
    pub fn judge(&self, done: &[Done]) -> Verdict {
        let unmet: Vec<usize> = self
            .criteria
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                !done
                    .iter()
                    .any(|d| d.capability == c.capability && d.proof.is_some_and(|p| p >= c.proof))
            })
            .map(|(i, _)| i)
            .collect();
        if unmet.is_empty() {
            Verdict::Met
        } else {
            Verdict::Unmet(unmet)
        }
    }
}
