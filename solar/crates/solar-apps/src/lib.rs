#![forbid(unsafe_code)]

mod manifest;
mod registry;
mod version;

pub use manifest::{AppKind, AppManifest, SignedManifest};
pub use registry::{AppState, AppView, Registry};
pub use version::Version;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
