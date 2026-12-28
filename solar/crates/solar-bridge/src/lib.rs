#![forbid(unsafe_code)]

mod adapter;

pub use adapter::{BridgeAdapter, Target, target_of};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
