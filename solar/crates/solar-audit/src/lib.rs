#![forbid(unsafe_code)]

mod chain;
mod entry;
pub mod hex;
mod verify;

pub use chain::Chain;
pub use entry::Entry;
pub use verify::{Verdict, verify};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
