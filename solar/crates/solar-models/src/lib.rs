#![forbid(unsafe_code)]

mod budget;
mod hardware;
mod provider;
mod router;

pub use budget::{Budget, Cost};
pub use hardware::{ComputeUnit, HardwareProfile};
pub use provider::{Locality, Provider, ProviderId, Registry, TaskClass};
pub use router::{Decision, Reason, Request, route};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
