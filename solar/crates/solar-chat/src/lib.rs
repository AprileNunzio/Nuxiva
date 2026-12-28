#![forbid(unsafe_code)]

mod frame;
mod store;

pub use store::{ConversationStore, ConversationSummary, MAX_MESSAGES};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
