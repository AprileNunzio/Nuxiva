use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};
use solar_fleet::{Dispatcher, Target};
use solar_hub::{AuditEntry, AuditLog, Connection, Hub, Level};
use solar_standby::Standby;
use solar_sync::{DeviceId, DeviceRegistry, DeviceState};

const MAX_TAGS: usize = 16;
const MAX_TAG_LEN: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeRecord {
    pub id: String,
    pub state: String,
    pub online: bool,
    pub load: u8,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandbyRecord {
    pub primary_key: Vec<u8>,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HubRecord {
    pub service: String,
    pub account: String,
    pub level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    pub at_ms: u64,
    pub action: String,
    pub prev: Vec<u8>,
    pub hash: Vec<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Roster {
    pub nodes: Vec<NodeRecord>,
    #[serde(default)]
    pub hub: Vec<HubRecord>,
    #[serde(default)]
    pub audit: Vec<AuditRecord>,
    pub standby: Option<StandbyRecord>,
}

#[derive(Debug)]
pub struct Restored {
    pub devices: DeviceRegistry,
    pub fleet: Dispatcher,
    pub standby: Option<Standby>,
    pub hub: Hub,
}

fn hash32(raw: &[u8]) -> SolarResult<[u8; 32]> {
    raw.try_into()
        .map_err(|_| SolarError::invalid("solar.error.overview.roster_audit"))
}

fn valid_tag(tag: &str) -> bool {
    (1..=MAX_TAG_LEN).contains(&tag.len())
        && tag
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Roster {
    pub fn restore(&self, now_ms: u64) -> SolarResult<Restored> {
        let mut devices = DeviceRegistry::new();
        let mut fleet = Dispatcher::new();
        for node in &self.nodes {
            if node.tags.len() > MAX_TAGS || !node.tags.iter().all(|t| valid_tag(t)) {
                return Err(SolarError::invalid("solar.error.overview.roster_tag"));
            }
            let id = DeviceId::parse(&node.id)?;
            devices.enroll(id.clone())?;
            match node.state.as_str() {
                "pending" => {}
                "trusted" => devices.approve(&id)?,
                "revoked" => devices.revoke(&id)?,
                _ => return Err(SolarError::invalid("solar.error.overview.roster_state")),
            }
            fleet.register(Target {
                device: id,
                tags: node.tags.clone(),
                online: node.online,
                load: node.load.min(100),
            })?;
        }
        let standby = self
            .standby
            .as_ref()
            .map(|s| {
                let bytes: [u8; 32] = s
                    .primary_key
                    .as_slice()
                    .try_into()
                    .map_err(|_| SolarError::invalid("solar.error.overview.roster_key"))?;
                let key = VerifyingKey::from_bytes(&bytes)
                    .map_err(|_| SolarError::invalid("solar.error.overview.roster_key"))?;
                Ok::<_, SolarError>(Standby::new(key, s.timeout_ms, now_ms))
            })
            .transpose()?;
        let connections = self
            .hub
            .iter()
            .map(|h| {
                let granted = match h.level.as_str() {
                    "read" => Level::Read,
                    "write" => Level::Write,
                    "admin" => Level::Admin,
                    _ => return Err(SolarError::invalid("solar.error.overview.roster_state")),
                };
                Ok(Connection {
                    service: h.service.clone(),
                    account: h.account.clone(),
                    granted,
                })
            })
            .collect::<SolarResult<Vec<_>>>()?;
        let entries = self
            .audit
            .iter()
            .map(|a| {
                Ok(AuditEntry {
                    at_ms: a.at_ms,
                    action: a.action.clone(),
                    prev: hash32(&a.prev)?,
                    hash: hash32(&a.hash)?,
                })
            })
            .collect::<SolarResult<Vec<_>>>()?;
        let hub = Hub::restore(connections, AuditLog::restore(entries)?)?;
        Ok(Restored {
            devices,
            fleet,
            standby,
            hub,
        })
    }

    #[must_use]
    pub fn capture(devices: &DeviceRegistry, fleet: &Dispatcher, hub: &Hub) -> Self {
        let nodes = devices
            .devices()
            .map(|(id, state)| {
                let target = fleet.targets().iter().find(|t| &t.device == id);
                NodeRecord {
                    id: id.as_str().to_owned(),
                    state: match state {
                        DeviceState::Pending => "pending",
                        DeviceState::Trusted => "trusted",
                        DeviceState::Revoked => "revoked",
                    }
                    .to_owned(),
                    online: target.is_some_and(|t| t.online),
                    load: target.map_or(0, |t| t.load),
                    tags: target.map_or_else(Vec::new, |t| t.tags.clone()),
                }
            })
            .collect();
        let hub_records = hub
            .connections()
            .map(|c| HubRecord {
                service: c.service.clone(),
                account: c.account.clone(),
                level: match c.granted {
                    Level::Read => "read",
                    Level::Write => "write",
                    Level::Admin => "admin",
                }
                .to_owned(),
            })
            .collect();
        let audit = hub
            .audit()
            .entries()
            .iter()
            .map(|e| AuditRecord {
                at_ms: e.at_ms,
                action: e.action.clone(),
                prev: e.prev.to_vec(),
                hash: e.hash.to_vec(),
            })
            .collect();
        Self {
            nodes,
            hub: hub_records,
            audit,
            standby: None,
        }
    }
}
