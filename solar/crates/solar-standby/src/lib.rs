#![forbid(unsafe_code)]

mod replica;

pub use replica::{Failover, Role, Snapshot, Standby};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
