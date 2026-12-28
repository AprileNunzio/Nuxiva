#![forbid(unsafe_code)]

pub mod error;
pub mod gate;

#[cfg(test)]
mod tests;

pub use error::{GateError, GateResult};
pub use gate::{Gate, GateConfig, Verdict};
