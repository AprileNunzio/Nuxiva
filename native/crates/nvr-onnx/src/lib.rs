#![forbid(unsafe_code)]

pub mod classes;
pub mod decode;
pub mod detector;

#[cfg(test)]
mod tests;

pub use detector::{OnnxDetector, OnnxError};
