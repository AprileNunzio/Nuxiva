use std::cell::Cell;

use crate::component::Policy;
use crate::edit::{Candidate, Scope};
use crate::error::{HarnessError, HarnessResult};
use crate::harness::Harness;
use crate::library::Library;

pub const MAX_SCORE: u16 = 1000;
pub const MAX_SUMMARY: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    pub score: u16,
    pub steps: u32,
    pub summary: String,
}

impl Trace {
    #[must_use]
    pub fn new(score: u16, steps: u32, summary: &str) -> Self {
        let mut end = summary.len().min(MAX_SUMMARY);
        while !summary.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        Self {
            score: score.min(MAX_SCORE),
            steps,
            summary: summary.get(..end).unwrap_or_default().to_owned(),
        }
    }
}

pub trait Executor {
    fn execute(&self, harness: &Harness, task: &str) -> HarnessResult<Trace>;
}

pub trait Proposer {
    fn propose(
        &self,
        base: &Harness,
        task: &str,
        baseline: &Trace,
        scope: Scope,
        library: &Library,
        count: usize,
    ) -> HarnessResult<Vec<Candidate>>;
}

#[derive(Debug)]
pub struct Metered<'a, E: Executor + ?Sized> {
    inner: &'a E,
    used: Cell<u32>,
    limit: u32,
}

impl<'a, E: Executor + ?Sized> Metered<'a, E> {
    #[must_use]
    pub fn new(inner: &'a E, limit: u32) -> Self {
        Self {
            inner,
            used: Cell::new(0),
            limit,
        }
    }

    #[must_use]
    pub fn used(&self) -> u32 {
        self.used.get()
    }
}

impl<E: Executor + ?Sized> Executor for Metered<'_, E> {
    fn execute(&self, harness: &Harness, task: &str) -> HarnessResult<Trace> {
        let used = self.used.get();
        if used >= self.limit {
            return Err(HarnessError::Budget);
        }
        self.used.set(used.saturating_add(1));
        self.inner.execute(harness, task)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub candidate: Candidate,
    pub harness: Harness,
    pub baseline: u16,
    pub score: u16,
    pub summary: String,
}

impl Evidence {
    #[must_use]
    pub fn delta(&self) -> i32 {
        i32::from(self.score).saturating_sub(i32::from(self.baseline))
    }
}

#[derive(Debug, Default)]
pub struct ProbeReport {
    pub evidence: Vec<Evidence>,
    pub pending: Vec<Candidate>,
    pub rejected: usize,
}

pub fn probe<E: Executor + ?Sized>(
    executor: &E,
    base: &Harness,
    baseline: &Trace,
    candidates: Vec<Candidate>,
    task: &str,
    policy: &Policy,
) -> HarnessResult<ProbeReport> {
    let mut report = ProbeReport::default();
    for candidate in candidates {
        if candidate.validate().is_err() {
            report.rejected = report.rejected.saturating_add(1);
            continue;
        }
        if candidate.touches_locked(policy).is_some() {
            report.pending.push(candidate);
            continue;
        }
        let Ok(harness) = candidate.apply(base, policy) else {
            report.rejected = report.rejected.saturating_add(1);
            continue;
        };
        match executor.execute(&harness, task) {
            Ok(trace) => report.evidence.push(Evidence {
                candidate,
                harness,
                baseline: baseline.score,
                score: trace.score.min(MAX_SCORE),
                summary: trace.summary,
            }),
            Err(HarnessError::Budget) => return Err(HarnessError::Budget),
            Err(_) => report.rejected = report.rejected.saturating_add(1),
        }
    }
    Ok(report)
}
