#![forbid(unsafe_code)]

pub mod breaker;
pub mod select;

#[cfg(test)]
mod tests;

pub use breaker::Breaker;
pub use select::{Node, Target, select};
