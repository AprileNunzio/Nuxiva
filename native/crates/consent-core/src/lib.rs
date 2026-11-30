#![forbid(unsafe_code)]

mod book;
mod error;
mod who;

pub use book::{Book, Lookup, MAX_PENDING, TTL_MS, View};
pub use error::{ConsentError, ConsentResult};
pub use who::Who;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
