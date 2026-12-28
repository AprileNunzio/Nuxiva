#![forbid(unsafe_code)]

pub mod chain;
pub mod detection;
pub mod nms;

#[cfg(test)]
mod tests;

pub use chain::{ChainOutcome, Detector, InferError, ProviderChain};
pub use detection::{Detection, Frame, Thresholds};
pub use nms::suppress;
