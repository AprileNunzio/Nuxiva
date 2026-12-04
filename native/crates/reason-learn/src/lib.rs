#![forbid(unsafe_code)]

mod error;
mod manifest;
mod scan;
mod writer;

pub use error::{LearnError, LearnResult, StoreError};
pub use manifest::{
    MAX_CONTENT, MAX_DEPTH, MAX_MANIFEST_BYTES, MAX_PROPOSALS, MAX_SOURCES, Manifest, Proposal,
    Provenance, ROOTS, parse, root_of,
};
pub use scan::{Finding, scan};
pub use writer::{Change, Outcome, Receipt, Store, apply, undo};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
