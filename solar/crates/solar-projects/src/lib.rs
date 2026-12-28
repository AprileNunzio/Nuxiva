#![forbid(unsafe_code)]

mod confine;
mod files;
mod fsio;
mod store;

pub use confine::{MAX_DEPTH, MAX_REL_BYTES};
pub use files::{Entry, MAX_FILE_BYTES, ProjectFiles};
pub use fsio::atomic_write;
pub use store::{Listing, ProjectStore};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
