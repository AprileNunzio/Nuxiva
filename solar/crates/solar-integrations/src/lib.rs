#![forbid(unsafe_code)]

mod discover;
mod home;
mod media;
mod voice;

pub use discover::{JointLimits, PlannedProbe, calibrate_gain, conservative_limits, plan};
pub use home::{ActuatorGuard, EntityMap, EntityState, Gate, Merge, StateSync};
pub use media::{EventLog, ListeningPolicy, SoundEvent, SoundKind, validate_stream_url};
pub use voice::{
    Action, Event, Phase, QuickCommand, Session, latency_within_budget, quick_command,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
