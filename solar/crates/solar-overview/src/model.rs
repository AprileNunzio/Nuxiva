use solar_hub::Level;
use solar_memory::MemoryLevel;
use solar_standby::Role;
use solar_sync::DeviceState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRow {
    pub level_key: &'static str,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubRow {
    pub service: String,
    pub account: String,
    pub level_key: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetRow {
    pub device: String,
    pub online: bool,
    pub trusted: bool,
    pub load: u8,
    pub tags: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub device: String,
    pub state_key: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandbyView {
    pub role_key: &'static str,
    pub epoch: u64,
    pub proposal_pending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub memory: Vec<MemoryRow>,
    pub memory_total: usize,
    pub hub: Vec<HubRow>,
    pub audit_entries: usize,
    pub audit_intact: bool,
    pub fleet: Vec<FleetRow>,
    pub devices: Vec<DeviceRow>,
    pub standby: StandbyView,
}

#[must_use]
pub const fn level_key(level: Level) -> &'static str {
    match level {
        Level::Read => "solar.level.read",
        Level::Write => "solar.level.write",
        Level::Admin => "solar.level.admin",
    }
}

#[must_use]
pub const fn role_key(role: Role) -> &'static str {
    match role {
        Role::Standby => "solar.role.standby",
        Role::Primary => "solar.role.primary",
    }
}

#[must_use]
pub const fn device_state_key(state: DeviceState) -> &'static str {
    match state {
        DeviceState::Pending => "solar.device.pending",
        DeviceState::Trusted => "solar.device.trusted",
        DeviceState::Revoked => "solar.device.revoked",
    }
}

pub(crate) const fn memory_level_key(level: MemoryLevel) -> &'static str {
    match level {
        MemoryLevel::Session => "solar.memory.session",
        MemoryLevel::Project => "solar.memory.project",
        MemoryLevel::User => "solar.memory.user",
        MemoryLevel::Organization => "solar.memory.organization",
    }
}

pub(crate) const MEMORY_LEVELS: [MemoryLevel; 4] = [
    MemoryLevel::Session,
    MemoryLevel::Project,
    MemoryLevel::User,
    MemoryLevel::Organization,
];
