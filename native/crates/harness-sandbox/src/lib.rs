#![forbid(unsafe_code)]

mod executor;
mod transport;
mod wire;

pub use executor::{Limits, MAX_SCORER_BYTES, MAX_TASK_BYTES, SandboxExecutor};
pub use transport::{MAX_RESPONSE_BYTES, Request, Response, Transport, UnixTransport};
pub use wire::{EXECUTE_PATH, SIGNATURE_HEADER, STATUS_PATH, TIMESTAMP_HEADER, key_ok, sign};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
