#![forbid(unsafe_code)]

mod delivery;
mod frame;
mod pace;
mod queue;

pub use delivery::{Backoff, Dedup, Outbound};
pub use frame::{Class, Decoder, Frame, MAGIC, MAX_PAYLOAD};
pub use pace::{Bucket, Heartbeat, Power};
pub use queue::SendQueue;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
