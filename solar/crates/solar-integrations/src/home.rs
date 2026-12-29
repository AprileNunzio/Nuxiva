use std::collections::BTreeMap;

use serde::Deserialize;
use solar_domain::{SolarError, SolarResult};
use solar_node::CapabilityId;

const MAX_ENTITIES: usize = 4096;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MapFile {
    domains: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct EntityMap {
    domains: BTreeMap<String, CapabilityId>,
}

impl EntityMap {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        let file: MapFile = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.integrations.map"))?;
        let mut domains = BTreeMap::new();
        for (domain, capability) in file.domains {
            domains.insert(domain, CapabilityId::parse(&capability)?);
        }
        Ok(Self { domains })
    }

    #[must_use]
    pub fn capability_for(&self, entity: &str) -> Option<&CapabilityId> {
        entity
            .split_once('.')
            .and_then(|(domain, _)| self.domains.get(domain))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Allowed,
    NeedsConfirmation,
}

const CONFIRM_DOMAINS: [&str; 4] = ["lock", "alarm", "cover_gate", "garage"];

#[derive(Debug)]
pub struct ActuatorGuard {
    allowed: BTreeMap<String, Vec<String>>,
    max_per_minute: u32,
    window_start_ms: u64,
    count: u32,
}

impl ActuatorGuard {
    #[must_use]
    pub const fn new(max_per_minute: u32) -> Self {
        Self {
            allowed: BTreeMap::new(),
            max_per_minute,
            window_start_ms: 0,
            count: 0,
        }
    }

    pub fn allow(&mut self, entity: &str, actions: &[&str]) {
        self.allowed.insert(
            entity.to_owned(),
            actions.iter().map(|a| (*a).to_owned()).collect(),
        );
    }

    pub fn check(&mut self, entity: &str, action: &str, now_ms: u64) -> SolarResult<Gate> {
        if now_ms.saturating_sub(self.window_start_ms) >= 60_000 {
            self.window_start_ms = now_ms;
            self.count = 0;
        }
        self.count = self.count.saturating_add(1);
        if self.count > self.max_per_minute {
            return Err(SolarError::limit("solar.error.integrations.rate"));
        }
        let permitted = self
            .allowed
            .get(entity)
            .is_some_and(|actions| actions.iter().any(|a| a == action));
        if !permitted {
            return Err(SolarError::denied("solar.error.integrations.action"));
        }
        let domain = entity.split_once('.').map_or("", |(d, _)| d);
        Ok(if CONFIRM_DOMAINS.contains(&domain) {
            Gate::NeedsConfirmation
        } else {
            Gate::Allowed
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityState {
    pub value: String,
    pub version: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merge {
    Applied,
    Duplicate,
    Conflict,
}

#[derive(Debug, Default)]
pub struct StateSync {
    states: BTreeMap<String, EntityState>,
}

impl StateSync {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn merge(&mut self, entity: &str, incoming: EntityState) -> SolarResult<Merge> {
        if !self.states.contains_key(entity) && self.states.len() >= MAX_ENTITIES {
            return Err(SolarError::limit("solar.error.integrations.entities"));
        }
        match self.states.get(entity) {
            Some(current) if current.version == incoming.version => {
                if current.value == incoming.value {
                    Ok(Merge::Duplicate)
                } else {
                    Ok(Merge::Conflict)
                }
            }
            Some(current) if current.version > incoming.version => Ok(Merge::Duplicate),
            _ => {
                self.states.insert(entity.to_owned(), incoming);
                Ok(Merge::Applied)
            }
        }
    }

    #[must_use]
    pub fn get(&self, entity: &str) -> Option<&EntityState> {
        self.states.get(entity)
    }
}
