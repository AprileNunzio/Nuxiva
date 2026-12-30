#![forbid(unsafe_code)]

mod primary;
mod replica;
mod state;

pub use primary::Primary;
pub use replica::{Failover, Role, Snapshot, Standby};
pub use state::{CoordinatorState, NodeEntry, promote_state};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests_state;
