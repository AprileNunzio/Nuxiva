use std::path::Path;

use solar_domain::{SolarError, SolarResult};
use solar_fleet::Dispatcher;
use solar_hub::Hub;
use solar_memory::{MemoryStore, import_sealed};
use solar_standby::Standby;
use solar_sync::DeviceRegistry;
use solar_vault::Vault;

use crate::model::{
    DeviceRow, FleetRow, HubRow, MEMORY_LEVELS, MemoryRow, Overview, StandbyView, device_state_key,
    level_key, memory_level_key, role_key,
};
use crate::roster::Roster;

const MEMORY_FILE: &str = "memory.sealed";
const ROSTER_FILE: &str = "roster.sealed";
const ROSTER_CONTEXT: &[u8] = b"solar.overview.roster.v1";
const MAX_FILE: u64 = 64 * 1024 * 1024;

fn read_limited(path: &Path) -> SolarResult<Option<Vec<u8>>> {
    let metadata = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(SolarError::io("solar.error.overview.read", &e)),
    };
    if metadata.len() > MAX_FILE {
        return Err(SolarError::limit("solar.error.overview.size"));
    }
    std::fs::read(path)
        .map(Some)
        .map_err(|e| SolarError::io("solar.error.overview.read", &e))
}

#[derive(Debug)]
pub struct Workspace {
    pub memory: MemoryStore,
    pub hub: Hub,
    pub fleet: Dispatcher,
    pub devices: DeviceRegistry,
    pub standby: Option<Standby>,
}

impl Workspace {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            memory: MemoryStore::new(),
            hub: Hub::new(),
            fleet: Dispatcher::new(),
            devices: DeviceRegistry::new(),
            standby: None,
        }
    }

    pub fn open(root: &Path, vault: &Vault, now_ms: u64) -> SolarResult<Self> {
        let mut workspace = Self::empty();
        if let Some(blob) = read_limited(&root.join(MEMORY_FILE))? {
            workspace.memory = import_sealed(&blob, vault)?;
        }
        if let Some(blob) = read_limited(&root.join(ROSTER_FILE))? {
            let plain = vault.open(ROSTER_CONTEXT, &blob)?;
            let roster: Roster = serde_json::from_slice(&plain)
                .map_err(|_| SolarError::integrity("solar.error.overview.roster"))?;
            let restored = roster.restore(now_ms)?;
            workspace.devices = restored.devices;
            workspace.fleet = restored.fleet;
            workspace.standby = restored.standby;
            workspace.hub = restored.hub;
        }
        Ok(workspace)
    }

    pub fn save_roster(&self, root: &Path, vault: &Vault) -> SolarResult<()> {
        let roster = Roster::capture(&self.devices, &self.fleet, &self.hub);
        let plain = serde_json::to_vec(&roster)
            .map_err(|_| SolarError::integrity("solar.error.overview.roster"))?;
        let blob = vault.seal(ROSTER_CONTEXT, &plain)?;
        let target = root.join(ROSTER_FILE);
        let staging = root.join(format!("{ROSTER_FILE}.tmp"));
        std::fs::write(&staging, blob)
            .and_then(|()| std::fs::rename(&staging, &target))
            .map_err(|e| SolarError::io("solar.error.overview.roster_write", &e))
    }

    #[must_use]
    pub fn overview(&self) -> Overview {
        let memory = MEMORY_LEVELS
            .iter()
            .map(|level| MemoryRow {
                level_key: memory_level_key(*level),
                count: self.memory.count(*level),
            })
            .collect();
        let hub = self
            .hub
            .connections()
            .map(|c| HubRow {
                service: c.service.clone(),
                account: c.account.clone(),
                level_key: level_key(c.granted),
            })
            .collect();
        let fleet = self
            .fleet
            .targets()
            .iter()
            .map(|t| FleetRow {
                device: t.device.as_str().to_owned(),
                online: t.online,
                trusted: self.devices.is_trusted(&t.device),
                load: t.load,
                tags: t.tags.len(),
            })
            .collect();
        let devices = self
            .devices
            .devices()
            .map(|(id, state)| DeviceRow {
                device: id.as_str().to_owned(),
                state_key: device_state_key(state),
            })
            .collect();
        let standby = self.standby.as_ref().map_or(
            StandbyView {
                role_key: "solar.role.none",
                epoch: 0,
                proposal_pending: false,
            },
            |s| StandbyView {
                role_key: role_key(s.role()),
                epoch: s.epoch(),
                proposal_pending: s.proposal_pending(),
            },
        );
        Overview {
            memory,
            memory_total: self.memory.len(),
            hub,
            audit_entries: self.hub.audit().entries().len(),
            audit_intact: self.hub.audit().verify().is_ok(),
            fleet,
            devices,
            standby,
        }
    }
}
