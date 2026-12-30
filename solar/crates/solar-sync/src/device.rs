use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};

const MAX_DEVICES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceId(String);

impl DeviceId {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        let valid = (4..=48).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if valid {
            Ok(Self(raw.to_owned()))
        } else {
            Err(SolarError::invalid("solar.error.sync.device_id"))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceState {
    Pending,
    Trusted,
    Revoked,
}

#[derive(Debug, Clone, Default)]
pub struct DeviceRegistry {
    devices: BTreeMap<DeviceId, DeviceState>,
}

impl DeviceRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enroll(&mut self, id: DeviceId) -> SolarResult<()> {
        if self.devices.contains_key(&id) {
            return Err(SolarError::conflict("solar.error.sync.device_exists"));
        }
        if self.devices.len() >= MAX_DEVICES {
            return Err(SolarError::limit("solar.error.sync.too_many_devices"));
        }
        self.devices.insert(id, DeviceState::Pending);
        Ok(())
    }

    pub fn approve(&mut self, id: &DeviceId) -> SolarResult<()> {
        match self.devices.get_mut(id) {
            Some(state @ DeviceState::Pending) => {
                *state = DeviceState::Trusted;
                Ok(())
            }
            Some(_) => Err(SolarError::conflict("solar.error.sync.device_state")),
            None => Err(SolarError::not_found("solar.error.sync.device_unknown")),
        }
    }

    pub fn revoke(&mut self, id: &DeviceId) -> SolarResult<()> {
        self.devices
            .get_mut(id)
            .map(|state| *state = DeviceState::Revoked)
            .ok_or_else(|| SolarError::not_found("solar.error.sync.device_unknown"))
    }

    pub fn devices(&self) -> impl Iterator<Item = (&DeviceId, DeviceState)> {
        self.devices.iter().map(|(id, state)| (id, *state))
    }

    #[must_use]
    pub fn is_trusted(&self, id: &DeviceId) -> bool {
        self.devices.get(id) == Some(&DeviceState::Trusted)
    }
}
