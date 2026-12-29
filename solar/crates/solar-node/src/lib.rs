#![forbid(unsafe_code)]

mod capability;
pub mod hex;
mod i18n;
mod ids;
mod manifest;
mod policy;
mod probe;
mod protocol;
pub mod signing;
#[cfg(feature = "testing")]
pub mod sim;
mod task;

pub use capability::{
    CapabilityId, Catalog, CatalogEntry, DeclaredCapability, ParamValue, Risk, Trust,
};
pub use i18n::{LOCALES, catalog, translate};
pub use ids::{NodeId, SemVer};
pub use manifest::{
    AdapterRef, CapabilityReport, Channel, FirmwareInfo, MANIFEST_SCHEMA, MAX_CAPABILITIES,
    MAX_MANIFEST_BYTES, ManifestBody, ModelInfo, NodeManifest, Power, Resources, Role,
};
pub use policy::{Action, POLICY_SCHEMA, RoutingPolicy, Rule, Weights};
pub use probe::{PROBE_SCHEMA, ProbeDefinition, ProbeKind, ProbeRequest};
pub use protocol::{
    Envelope, MAX_ENVELOPE_BYTES, MessageKind, ProtocolWindow, SUPPORTED_MAJORS, VersionRefusal,
};
pub use task::{Budget, DataClass, Preferences, TASK_SCHEMA, Task, TaskKind};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
