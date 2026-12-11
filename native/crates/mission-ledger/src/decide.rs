use serde::Serialize;

use crate::ledger::{Ledger, Status};
use crate::spec::Budget;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Remaining {
    pub runs: u32,
    pub steps: u32,
    pub tokens: u64,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Work {
    pub milestone: u16,
    pub of: u16,
    pub attempt: u8,
    pub title: String,
    pub criteria: Vec<String>,
    pub feedback: Vec<String>,
    pub achieved: Vec<String>,
    pub remaining: Remaining,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Decision {
    Work(Work),
    Stop { status: Status, reason: String },
}

fn remaining(budget: &Budget, ledger: &Ledger, now_s: u64) -> Remaining {
    let elapsed = now_s.saturating_sub(ledger.started_s);
    Remaining {
        runs: budget.runs.saturating_sub(ledger.spent.runs),
        steps: budget.steps.saturating_sub(ledger.spent.steps),
        tokens: budget.tokens.saturating_sub(ledger.spent.tokens),
        seconds: budget.wall_s.saturating_sub(elapsed),
    }
}

fn exhausted(left: &Remaining) -> Option<&'static str> {
    if left.seconds == 0 {
        Some("wall")
    } else if left.runs == 0 {
        Some("runs")
    } else if left.steps == 0 {
        Some("steps")
    } else if left.tokens == 0 {
        Some("tokens")
    } else {
        None
    }
}

fn feedback(ledger: &Ledger) -> Vec<String> {
    ledger
        .history
        .iter()
        .filter(|e| e.milestone == ledger.cursor && !e.passed)
        .flat_map(|e| {
            e.missing
                .iter()
                .cloned()
                .chain((!e.note.is_empty()).then(|| e.note.clone()))
        })
        .collect()
}

fn achieved(ledger: &Ledger) -> Vec<String> {
    ledger
        .history
        .iter()
        .filter(|e| e.passed)
        .filter_map(|e| {
            let title = &ledger.spec.milestones.get(usize::from(e.milestone))?.title;
            Some(if e.note.is_empty() {
                title.clone()
            } else {
                format!("{title}: {}", e.note)
            })
        })
        .collect()
}

#[must_use]
pub fn next(ledger: &mut Ledger, now_s: u64) -> Decision {
    if ledger.status == Status::Running {
        let left = remaining(&ledger.spec.budget, ledger, now_s);
        if let Some(reason) = exhausted(&left) {
            ledger.close(Status::Exhausted, reason);
        } else if let Some(stage) = ledger.current() {
            return Decision::Work(Work {
                milestone: ledger.cursor,
                of: u16::try_from(ledger.spec.milestones.len()).unwrap_or(u16::MAX),
                attempt: ledger.attempt,
                title: stage.title.clone(),
                criteria: stage.criteria.clone(),
                feedback: feedback(ledger),
                achieved: achieved(ledger),
                remaining: left,
            });
        }
    }
    Decision::Stop {
        status: ledger.status,
        reason: ledger.reason.clone(),
    }
}
