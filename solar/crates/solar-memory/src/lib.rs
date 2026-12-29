#![forbid(unsafe_code)]

mod consolidation;
mod entry;
mod sealed;
mod search;
mod store;

pub use consolidation::{Consolidator, Proposal, ProposalId, ProposalStatus};
pub use entry::{MAX_REVISIONS, MAX_TEXT_BYTES, MemoryKey, MemoryLevel, MemoryText, Revision};
pub use sealed::{export_sealed, import_sealed};
pub use search::{Embedder, Hit, cosine};
pub use store::MemoryStore;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp
)]
mod tests;
