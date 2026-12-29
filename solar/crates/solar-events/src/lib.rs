#![forbid(unsafe_code)]

mod bus;
mod event;
mod handler;

pub use bus::{EventBus, Subscription};
pub use event::{Event, MAX_PAYLOAD_BYTES, Topic};
pub use handler::{ERROR_TOPIC, GlobalErrorHandler, Severity};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
