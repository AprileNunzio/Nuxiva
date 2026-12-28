#![forbid(unsafe_code)]

pub mod ring;

#[cfg(test)]
mod tests;

pub use ring::{Entry, Ring, RingConfig};
