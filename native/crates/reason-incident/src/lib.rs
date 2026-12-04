#![forbid(unsafe_code)]

mod desk;
mod error;
mod shape;

pub use desk::{Action, Desk, Group, MAX_GROUPS, MAX_RETRIES, MAX_STATE_BYTES, Observation, STORM};
pub use error::{IncidentError, IncidentResult};
pub use shape::{MAX_SHAPE, fingerprint, mask};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
