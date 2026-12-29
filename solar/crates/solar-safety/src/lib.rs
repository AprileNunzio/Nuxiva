#![forbid(unsafe_code)]

mod envelope;
mod estop;
mod skills;

pub use envelope::{Envelope, MotionCommand, Region, SafetyController};
pub use estop::{MotionState, Watchdog};
pub use skills::{Autonomy, SkillRegistry, SkillState};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
