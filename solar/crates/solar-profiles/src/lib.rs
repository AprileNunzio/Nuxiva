#![forbid(unsafe_code)]

mod aggregate;
mod firmware;
mod profile;
mod report;
mod revocation;
mod scrub;

pub use aggregate::{Aggregator, Thresholds};
pub use firmware::{FirmwarePlan, ModuleCatalog, ModuleSpec};
pub use profile::{
    Budget, DeviceMatch, DeviceProfile, Maturity, PROFILE_SCHEMA, ProfileStore, SignedProfile,
};
pub use report::{Aggregates, Consent, Report, ReportDraft, install_id};
pub use revocation::RevocationList;
pub use scrub::{contains_personal, scrub};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
