use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::budget::Cost;

const MAX_PROVIDERS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProviderId(String);

impl ProviderId {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        let valid = (2..=40).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if valid {
            Ok(Self(raw.to_owned()))
        } else {
            Err(SolarError::invalid("solar.error.models.provider_id"))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Locality {
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskClass {
    Light,
    Reasoning,
    Vision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    pub id: ProviderId,
    pub locality: Locality,
    pub classes: Vec<TaskClass>,
    pub needs_mb: u32,
    pub cost_per_call: Cost,
    pub priority: u8,
}

#[derive(Debug, Clone, Default)]
pub struct Registry {
    providers: BTreeMap<ProviderId, Provider>,
}

impl Registry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, provider: Provider) -> SolarResult<()> {
        if self.providers.contains_key(&provider.id) {
            return Err(SolarError::conflict("solar.error.models.duplicate"));
        }
        if self.providers.len() >= MAX_PROVIDERS {
            return Err(SolarError::limit("solar.error.models.too_many"));
        }
        self.providers.insert(provider.id.clone(), provider);
        Ok(())
    }

    pub fn all(&self) -> impl Iterator<Item = &Provider> {
        self.providers.values()
    }
}
