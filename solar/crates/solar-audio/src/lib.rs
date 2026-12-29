#![forbid(unsafe_code)]

mod arbiter;
mod gate;
mod handoff;
mod output;

pub use arbiter::{Arbiter, ArbiterConfig, Outcome, WakeScore};
pub use gate::{AudioGate, GateState};
pub use handoff::{Frame, MAX_GAP_MS, PreRoll, merge};
pub use output::{DoNotDisturb, Priority, Speaker, choose_output, duck_levels};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
