use serde::{Deserialize, Serialize};

use crate::error::{MissionError, MissionResult};
use crate::spec::{MAX_CRITERIA, MAX_CRITERION, Milestone, Spec};

pub const MAX_NOTE: usize = 2000;
pub const MAX_REASON: usize = 300;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    pub runs: u32,
    pub steps: u32,
    pub tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Judgement {
    pub score: u8,
    #[serde(default)]
    pub missing: Vec<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub milestone: u16,
    pub attempt: u8,
    pub score: u8,
    pub passed: bool,
    pub missing: Vec<String>,
    pub note: String,
    pub at_s: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Done,
    Exhausted,
    Escalated,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    pub spec: Spec,
    pub started_s: u64,
    pub cursor: u16,
    pub attempt: u8,
    pub spent: Usage,
    pub history: Vec<Entry>,
    pub status: Status,
    #[serde(default)]
    pub reason: String,
}

fn clip(text: &str, max: usize) -> String {
    let mut out = String::new();
    for c in text.chars().filter(|c| !c.is_control() || *c == '\n') {
        if out.len().saturating_add(c.len_utf8()) > max {
            break;
        }
        out.push(c);
    }
    out
}

impl Judgement {
    fn sanitized(&self) -> MissionResult<Self> {
        if self.score > 100 || self.missing.len() > MAX_CRITERIA.saturating_mul(2) {
            return Err(MissionError::Invalid("judgement"));
        }
        Ok(Self {
            score: self.score,
            missing: self
                .missing
                .iter()
                .map(|m| clip(m, MAX_CRITERION))
                .collect(),
            note: clip(&self.note, MAX_NOTE),
        })
    }
}

impl Usage {
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self {
            runs: self.runs.saturating_add(other.runs),
            steps: self.steps.saturating_add(other.steps),
            tokens: self.tokens.saturating_add(other.tokens),
        }
    }
}

impl Ledger {
    pub fn open(spec: Spec, now_s: u64) -> MissionResult<Self> {
        spec.validate()?;
        Ok(Self {
            spec,
            started_s: now_s,
            cursor: 0,
            attempt: 0,
            spent: Usage::default(),
            history: Vec::new(),
            status: Status::Running,
            reason: String::new(),
        })
    }

    pub fn validate(&self) -> MissionResult<()> {
        self.spec.validate()?;
        let total = self.spec.milestones.len();
        let cursor = usize::from(self.cursor);
        let limit = total.saturating_mul(usize::from(self.spec.retries).saturating_add(1));
        let coherent = cursor <= total
            && (cursor < total || self.status != Status::Running)
            && self.attempt <= self.spec.retries
            && self.history.len() <= limit
            && self.reason.len() <= MAX_REASON;
        if coherent {
            Ok(())
        } else {
            Err(MissionError::State("incoherent"))
        }
    }

    #[must_use]
    pub fn current(&self) -> Option<&Milestone> {
        self.spec.milestones.get(usize::from(self.cursor))
    }

    pub fn record(&mut self, now_s: u64, usage: Usage, judgement: &Judgement) -> MissionResult<()> {
        if self.status != Status::Running {
            return Err(MissionError::State("closed"));
        }
        let verdict = judgement.sanitized()?;
        let passed = verdict.score >= self.spec.threshold;
        self.spent = self.spent.plus(usage);
        self.history.push(Entry {
            milestone: self.cursor,
            attempt: self.attempt,
            score: verdict.score,
            passed,
            missing: verdict.missing,
            note: verdict.note,
            at_s: now_s,
        });
        if passed {
            self.advance();
        } else if self.attempt >= self.spec.retries {
            self.close(Status::Escalated, "judge");
        } else {
            self.attempt = self.attempt.saturating_add(1);
        }
        Ok(())
    }

    fn advance(&mut self) {
        self.cursor = self.cursor.saturating_add(1);
        self.attempt = 0;
        if usize::from(self.cursor) >= self.spec.milestones.len() {
            self.close(Status::Done, "complete");
        }
    }

    pub fn close(&mut self, status: Status, reason: &str) {
        self.status = status;
        self.reason = clip(reason, MAX_REASON);
    }

    pub fn cancel(&mut self, reason: &str) -> MissionResult<()> {
        if self.status != Status::Running {
            return Err(MissionError::State("closed"));
        }
        self.close(
            Status::Cancelled,
            if reason.trim().is_empty() {
                "cancelled"
            } else {
                reason
            },
        );
        Ok(())
    }
}
