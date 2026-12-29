#![forbid(unsafe_code)]

mod conflict;
mod device;
mod oplog;
mod retention;
mod storage;

pub use conflict::{FileState, Resolution, resolve_file};
pub use device::{DeviceId, DeviceRegistry, DeviceState};
pub use oplog::{Op, OpLog, VersionVector};
pub use retention::{Retention, select_keep};
pub use storage::{DataKind, DiskStatus, StorageAdvice, StorageMap, advise};

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
