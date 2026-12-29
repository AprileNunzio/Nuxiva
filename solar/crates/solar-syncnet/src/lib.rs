#![forbid(unsafe_code)]

mod message;
mod session;

pub use message::{Message, WireOp};
pub use session::{exchange_as_client, exchange_as_server};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
