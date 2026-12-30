#![forbid(unsafe_code)]

mod graph;
mod restart;

pub use graph::{Graph, ServiceDef, StartKind};
pub use restart::Restart;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
