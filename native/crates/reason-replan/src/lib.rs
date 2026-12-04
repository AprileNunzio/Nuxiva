#![forbid(unsafe_code)]

mod attempt;
mod error;
mod tracker;

pub use attempt::{Attempt, Kind, MAX_ARG_KEYS, from_report, kind_of};
pub use error::{ReplanError, ReplanResult};
pub use tracker::{
    Decision, MAX_REPLANS, MAX_SAME_FAMILY, MAX_STATE_BYTES, MAX_TRACKED, Reason, Tracker,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
