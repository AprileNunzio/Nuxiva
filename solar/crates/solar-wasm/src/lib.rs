#![forbid(unsafe_code)]

mod sandbox;

pub use sandbox::{Limits, WasmSandbox};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
