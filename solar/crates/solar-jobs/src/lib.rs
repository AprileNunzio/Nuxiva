#![forbid(unsafe_code)]

mod engine;
mod journal;
mod model;
mod workers;

pub use engine::{Engine, Limits};
pub use journal::{FileJournal, Journal, MemoryJournal};
pub use model::{Class, Event, JobRecord, JobSpec, JobState, Payload, Reason};
pub use workers::{Notifier, Runner, run_next};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
