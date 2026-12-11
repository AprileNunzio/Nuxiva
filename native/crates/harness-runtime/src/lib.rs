#![forbid(unsafe_code)]

mod config;
mod prompt;
mod proposer;
mod runner;

pub use config::{Config, loopback, parse_window};
pub use prompt::{SYSTEM, user_prompt};
pub use proposer::{OllamaProposer, parse_candidates};
pub use runner::{load_tasks, read_bounded, read_secret, run, run_now, write_private};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
