use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::path::VfsPath;
use crate::zone::Zone;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashEntry {
    pub original: VfsPath,
    pub stored: VfsPath,
    pub deleted_ms: u64,
}

pub fn trash_target(
    owner: &str,
    original: &VfsPath,
    now_ms: u64,
    sequence: u32,
) -> SolarResult<TrashEntry> {
    if matches!(Zone::of(original), Zone::Trash | Zone::Root | Zone::Unknown) {
        return Err(SolarError::invalid("solar.error.vfs.trash"));
    }
    let name = original
        .name()
        .ok_or(SolarError::invalid("solar.error.vfs.trash"))?;
    let base = VfsPath::root().join("cestino")?.join(owner)?;
    let stored = base.join(&format!("{now_ms}-{sequence}-{name}"))?;
    Ok(TrashEntry {
        original: original.clone(),
        stored,
        deleted_ms: now_ms,
    })
}

#[must_use]
pub fn expired(entries: &[TrashEntry], now_ms: u64, retention_ms: u64) -> Vec<&TrashEntry> {
    entries
        .iter()
        .filter(|e| now_ms.saturating_sub(e.deleted_ms) >= retention_ms)
        .collect()
}
