#![forbid(unsafe_code)]

mod model;
mod roster;
mod workspace;

pub use model::{
    DeviceRow, FleetRow, HubRow, MemoryRow, Overview, StandbyView, device_state_key, level_key,
    role_key,
};
pub use roster::{AuditRecord, HubRecord, NodeRecord, Roster, StandbyRecord};
pub use workspace::Workspace;

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
