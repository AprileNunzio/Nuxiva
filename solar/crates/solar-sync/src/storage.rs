use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DataKind {
    Brain,
    Projects,
    HeavyBinaries,
    Backups,
    Models,
    Cache,
    Workspace,
}

#[derive(Debug, Clone, Default)]
pub struct StorageMap {
    targets: BTreeMap<DataKind, String>,
}

impl StorageMap {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn assign(&mut self, kind: DataKind, path: &str) -> SolarResult<()> {
        let hostile = path.is_empty()
            || path.len() > 240
            || path.chars().any(char::is_control)
            || path.split(['\\', '/']).any(|p| p == "..");
        if hostile {
            return Err(SolarError::invalid("solar.error.storage.path"));
        }
        self.targets.insert(kind, path.to_owned());
        Ok(())
    }

    #[must_use]
    pub fn target(&self, kind: DataKind) -> Option<&str> {
        self.targets.get(&kind).map(String::as_str)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DiskStatus {
    pub total_mb: u64,
    pub free_mb: u64,
    pub is_system_disk: bool,
    pub healthy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageAdvice {
    Ok,
    ConfirmSystemDisk,
    LowSpace,
    DiskErrors,
}

#[must_use]
pub const fn advise(disk: DiskStatus, confirmed: bool) -> StorageAdvice {
    if !disk.healthy {
        StorageAdvice::DiskErrors
    } else if disk.total_mb == 0 || disk.free_mb.saturating_mul(10) < disk.total_mb {
        StorageAdvice::LowSpace
    } else if disk.is_system_disk && !confirmed {
        StorageAdvice::ConfirmSystemDisk
    } else {
        StorageAdvice::Ok
    }
}
