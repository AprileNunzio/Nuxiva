#![forbid(unsafe_code)]

pub mod actuator;
pub mod catalog;
pub mod error;
pub mod ota;
pub mod plan;

pub use actuator::{Guard, Limits};
pub use error::{FirmwareError, FirmwareResult};
pub use ota::{Ota, Outcome, Slot};
pub use plan::{Board, BuildPlan, FirmwareProfile, Hardening, plan};

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod tests;
