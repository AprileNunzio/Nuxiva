#![forbid(unsafe_code)]

mod bridge;
mod inbox;

pub use bridge::{Built, build_manifest, commit, commit_versioned};
pub use inbox::{MAX_BATCH, MAX_FILE_BYTES, deliver, render};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
