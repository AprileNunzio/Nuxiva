#![forbid(unsafe_code)]

mod decide;
mod error;
mod ledger;
mod spec;

pub use decide::{Decision, Remaining, Work, next};
pub use error::{MissionError, MissionResult};
pub use ledger::{Entry, Judgement, Ledger, MAX_NOTE, MAX_REASON, Status, Usage};
pub use spec::{
    Budget, MAX_CRITERIA, MAX_CRITERION, MAX_GOAL, MAX_MILESTONES, MAX_RETRIES, MAX_RUNS,
    MAX_STEPS, MAX_TITLE, MAX_TOKENS, MAX_WALL_S, MIN_WALL_S, Milestone, Spec,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
