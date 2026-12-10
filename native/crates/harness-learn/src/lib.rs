#![forbid(unsafe_code)]

mod bridge;

pub use bridge::{Built, build_manifest, commit};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
