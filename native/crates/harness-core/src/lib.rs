#![forbid(unsafe_code)]

mod component;
mod compose;
mod edit;
mod error;
mod harness;
mod library;
mod pareto;
mod probe;
mod recursion;
mod screen;

pub use component::{Component, Policy};
pub use compose::{Composition, compose, ranked};
pub use edit::{Candidate, Edit, MAX_EDITS_PER_CANDIDATE, MAX_RATIONALE, Op, Scope};
pub use error::{HarnessError, HarnessResult};
pub use harness::{
    Harness, MAX_CONTENT, MAX_DOCUMENT_BYTES, MAX_ENTRIES_PER_COMPONENT, MAX_NAME, MAX_TOTAL_BYTES,
};
pub use library::{Lesson, Library, MAX_LESSON_TEXT, MAX_LESSONS, Provenance};
pub use pareto::{MAX_CANDIDATES, MAX_TASKS, dominates, front, pick, wins};
pub use probe::{Evidence, Executor, MAX_SCORE, Metered, ProbeReport, Proposer, Trace, probe};
pub use recursion::{Budget, MAX_EXECUTIONS, MAX_K, Mode, Outcome, Run, run_mode};
pub use screen::{name_ok, screen_text};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
