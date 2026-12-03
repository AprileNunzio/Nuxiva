#![forbid(unsafe_code)]

mod affinity;
mod config;
mod decide;
mod error;
mod model;

pub use affinity::{affinity, relatedness, same_widget};
pub use config::{BPS, Config, MAX_ENTITIES, MAX_REQUEST_BYTES, MAX_SURFACES};
pub use decide::{decide, decide_json};
pub use error::{DeckError, DeckResult};
pub use model::{
    Answer, Arrival, Decision, Incoming, Layout, Outcome, Reason, Request, Surface, Verdict,
};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
