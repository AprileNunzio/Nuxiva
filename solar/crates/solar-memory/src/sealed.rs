use solar_domain::{SolarError, SolarResult};
use solar_vault::Vault;

use crate::store::MemoryStore;

const CONTEXT: &[u8] = b"solar.memory.snapshot.v1";
const MAX_SNAPSHOT_BYTES: usize = 64 * 1024 * 1024;

pub fn export_sealed(store: &MemoryStore, vault: &Vault) -> SolarResult<Vec<u8>> {
    let plain = serde_json::to_vec(store)
        .map_err(|_| SolarError::integrity("solar.error.memory.serialize"))?;
    vault.seal(CONTEXT, &plain)
}

pub fn import_sealed(blob: &[u8], vault: &Vault) -> SolarResult<MemoryStore> {
    if blob.len() > MAX_SNAPSHOT_BYTES {
        return Err(SolarError::limit("solar.error.memory.snapshot_size"));
    }
    let plain = vault.open(CONTEXT, blob)?;
    serde_json::from_slice(&plain).map_err(|_| SolarError::integrity("solar.error.memory.snapshot"))
}
