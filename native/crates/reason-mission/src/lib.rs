#![forbid(unsafe_code)]

mod contract;
mod error;
mod scope;

pub use contract::{
    Breach, Contract, Criterion, Done, MAX_CONTRACT_BYTES, MAX_CRITERIA, MAX_EFFECTS, MAX_SCOPES,
    MAX_STEPS, MAX_WALL_MS, Planned, Proof, Verdict,
};
pub use error::{MissionError, MissionResult};
pub use scope::{MAX_PATH_BYTES, inside, normalize};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
