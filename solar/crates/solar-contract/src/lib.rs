#![forbid(unsafe_code)]

mod capability;
mod manifest;
mod storage;
mod version;

pub use capability::{Capability, CapabilitySet};
pub use manifest::{
    Isolation, MAX_MANIFEST_BYTES, MAX_TOOLS, PluginId, PluginKind, PluginManifest, PluginVersion,
    ToolDescriptor,
};
pub use storage::{DEFAULT_DATA_DIR, DataRoot};
pub use version::{ContractVersion, ContractWindow};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
