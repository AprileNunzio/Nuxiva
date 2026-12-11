use std::path::Path;

use harness_core::{
    Budget, Executor, Harness, HarnessResult, Lesson, Library, Proposer, Run, run_mode,
};
use reason_learn::{GitStore, Store};

use crate::plan::{Plan, Task};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Finished,
    OutsideWindow,
    BudgetSpent,
    TaskLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub harness: Harness,
    pub tasks_run: usize,
    pub improved: usize,
    pub executions: u32,
    pub lessons_added: usize,
    pub proposals_delivered: usize,
    pub failures: usize,
    pub stop: Stop,
}

pub trait Knowledge {
    fn save(&mut self, lessons: &[Lesson]) -> HarnessResult<()>;
}

#[derive(Debug)]
pub struct Plain<S: Store>(pub S);

#[derive(Debug)]
pub struct Versioned(pub GitStore);

impl<S: Store> Knowledge for Plain<S> {
    fn save(&mut self, lessons: &[Lesson]) -> HarnessResult<()> {
        harness_learn::commit(&mut self.0, lessons).map(|_| ())
    }
}

impl Knowledge for Versioned {
    fn save(&mut self, lessons: &[Lesson]) -> HarnessResult<()> {
        harness_learn::commit_versioned(&mut self.0, lessons).map(|_| ())
    }
}

pub struct Night<'a, E: Executor + ?Sized, P: Proposer + ?Sized, S: Knowledge> {
    pub run: &'a Run<'a, E, P>,
    pub store: &'a mut S,
    pub inbox: &'a Path,
    pub clock: &'a dyn Fn() -> u16,
}

impl<E: Executor + ?Sized, P: Proposer + ?Sized, S: Knowledge> std::fmt::Debug
    for Night<'_, E, P, S>
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Night").finish_non_exhaustive()
    }
}

pub fn run_night<E: Executor + ?Sized, P: Proposer + ?Sized, S: Knowledge>(
    night: &mut Night<'_, E, P, S>,
    plan: &Plan,
    base: &Harness,
    tasks: &[Task],
    library: &mut Library,
) -> HarnessResult<Report> {
    let mut report = Report {
        harness: base.clone(),
        tasks_run: 0,
        improved: 0,
        executions: 0,
        lessons_added: 0,
        proposals_delivered: 0,
        failures: 0,
        stop: Stop::Finished,
    };
    for task in tasks {
        if report.tasks_run >= plan.max_tasks {
            report.stop = Stop::TaskLimit;
            break;
        }
        if !plan.window.contains((night.clock)()) {
            report.stop = Stop::OutsideWindow;
            break;
        }
        let remaining = plan.night_executions.saturating_sub(report.executions);
        if remaining == 0 {
            report.stop = Stop::BudgetSpent;
            break;
        }
        let budget = Budget::new(
            plan.budget.k,
            plan.budget.max_executions.min(remaining),
            plan.budget.margin,
        )?;
        let Ok(outcome) = run_mode(
            plan.mode,
            night.run,
            &report.harness,
            &task.text,
            &task.domain,
            budget,
            library,
        ) else {
            report.failures = report.failures.saturating_add(1);
            report.tasks_run = report.tasks_run.saturating_add(1);
            continue;
        };
        report.tasks_run = report.tasks_run.saturating_add(1);
        report.executions = report.executions.saturating_add(outcome.executions);
        report.lessons_added = report.lessons_added.saturating_add(outcome.lessons_added);
        if outcome.score > outcome.baseline {
            report.improved = report.improved.saturating_add(1);
            report.harness = outcome.harness;
        }
        if !outcome.pending.is_empty() {
            let (written, _) = harness_learn::deliver(night.inbox, &task.domain, &outcome.pending)?;
            report.proposals_delivered = report.proposals_delivered.saturating_add(written);
        }
    }
    if !library.is_empty() {
        night.store.save(library.lessons())?;
    }
    Ok(report)
}
