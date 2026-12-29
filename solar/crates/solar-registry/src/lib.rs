#![forbid(unsafe_code)]

mod anomaly;
mod discovery;
mod registry;
mod state;

pub use anomaly::{AnomalyMonitor, Observation, Reason, Thresholds};
pub use discovery::{Announce, DiscoveryFilter};
pub use registry::{NodeRecord, Registry};
pub use state::{NodeState, StateChange};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
