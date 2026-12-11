#![forbid(unsafe_code)]

mod job;
mod plan;

pub use job::{Knowledge, Night, Plain, Report, Stop, Versioned, run_night};
pub use plan::{
    MAX_NIGHT_EXECUTIONS, MAX_TASK_TEXT, MAX_TASKS, MINUTES_PER_DAY, Plan, Task, Window,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
