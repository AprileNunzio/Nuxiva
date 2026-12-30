#![forbid(unsafe_code)]

mod client;
mod decision;
mod http;

pub use client::{OllamaClient, OllamaConfig};
pub use decision::parse_decision;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
