use serde::{Deserialize, Serialize};

use crate::error::{MissionError, MissionResult};

pub const MAX_GOAL: usize = 4000;
pub const MAX_TITLE: usize = 200;
pub const MAX_CRITERION: usize = 400;
pub const MAX_MILESTONES: usize = 32;
pub const MAX_CRITERIA: usize = 8;
pub const MAX_RETRIES: u8 = 5;
pub const MAX_RUNS: u32 = 500;
pub const MAX_STEPS: u32 = 20_000;
pub const MAX_TOKENS: u64 = 50_000_000;
pub const MIN_WALL_S: u64 = 60;
pub const MAX_WALL_S: u64 = 30 * 86_400;

const fn default_threshold() -> u8 {
    70
}

const fn default_retries() -> u8 {
    2
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub runs: u32,
    pub steps: u32,
    pub tokens: u64,
    pub wall_s: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Milestone {
    pub title: String,
    pub criteria: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub goal: String,
    pub milestones: Vec<Milestone>,
    pub budget: Budget,
    #[serde(default = "default_threshold")]
    pub threshold: u8,
    #[serde(default = "default_retries")]
    pub retries: u8,
}

fn text_ok(text: &str, max: usize) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && text.len() <= max && !text.chars().any(|c| c.is_control() && c != '\n')
}

impl Budget {
    fn validate(&self) -> MissionResult<()> {
        let ok = (1..=MAX_RUNS).contains(&self.runs)
            && (1..=MAX_STEPS).contains(&self.steps)
            && (1..=MAX_TOKENS).contains(&self.tokens)
            && (MIN_WALL_S..=MAX_WALL_S).contains(&self.wall_s);
        if ok {
            Ok(())
        } else {
            Err(MissionError::Invalid("budget"))
        }
    }
}

impl Milestone {
    fn validate(&self) -> MissionResult<()> {
        if !text_ok(&self.title, MAX_TITLE) {
            return Err(MissionError::Invalid("milestone_title"));
        }
        if self.criteria.is_empty() || self.criteria.len() > MAX_CRITERIA {
            return Err(MissionError::Invalid("criteria"));
        }
        if self.criteria.iter().any(|c| !text_ok(c, MAX_CRITERION)) {
            return Err(MissionError::Invalid("criterion"));
        }
        Ok(())
    }
}

impl Spec {
    pub fn validate(&self) -> MissionResult<()> {
        if !text_ok(&self.goal, MAX_GOAL) {
            return Err(MissionError::Invalid("goal"));
        }
        if self.milestones.is_empty() || self.milestones.len() > MAX_MILESTONES {
            return Err(MissionError::Invalid("milestones"));
        }
        if !(1..=100).contains(&self.threshold) {
            return Err(MissionError::Invalid("threshold"));
        }
        if self.retries > MAX_RETRIES {
            return Err(MissionError::Invalid("retries"));
        }
        self.budget.validate()?;
        self.milestones.iter().try_for_each(Milestone::validate)
    }
}
