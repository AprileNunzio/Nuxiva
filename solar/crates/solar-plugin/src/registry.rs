use std::collections::BTreeMap;

use serde_json::Value;
use solar_contract::{CapabilitySet, ContractWindow, PluginId};
use solar_domain::{SolarError, SolarResult};
use solar_events::{Event, EventBus, Topic};

use crate::host::{MAX_INPUT_BYTES, MAX_OUTPUT_BYTES, PluginHost};

const MAX_PLUGINS: usize = 128;

#[derive(Debug, Clone, Copy)]
pub struct RegistryPolicy {
    pub window: ContractWindow,
    pub granted: CapabilitySet,
}

#[derive(Debug)]
pub struct PluginRegistry {
    policy: RegistryPolicy,
    bus: EventBus,
    plugins: BTreeMap<PluginId, Box<dyn PluginHost>>,
}

fn size_of(value: &Value) -> SolarResult<usize> {
    serde_json::to_vec(value)
        .map(|bytes| bytes.len())
        .map_err(|_| SolarError::invalid("solar.error.plugin.payload"))
}

impl PluginRegistry {
    #[must_use]
    pub const fn new(policy: RegistryPolicy, bus: EventBus) -> Self {
        Self {
            policy,
            bus,
            plugins: BTreeMap::new(),
        }
    }

    pub fn install(&mut self, host: Box<dyn PluginHost>, at_ms: u64) -> SolarResult<()> {
        let manifest = host.manifest();
        self.policy.window.require(manifest.contract)?;
        if !manifest.capabilities.is_subset_of(self.policy.granted) {
            return Err(SolarError::denied("solar.error.plugin.capability_denied"));
        }
        if self.plugins.contains_key(&manifest.id) {
            return Err(SolarError::conflict("solar.error.plugin.already_installed"));
        }
        if self.plugins.len() >= MAX_PLUGINS {
            return Err(SolarError::limit("solar.error.plugin.too_many"));
        }
        let id = manifest.id.clone();
        let payload = serde_json::json!({ "id": id.as_str() });
        self.plugins.insert(id, host);
        let event = Event::new(Topic::parse("solar.plugin.installed")?, 1, at_ms, payload)?;
        self.bus.publish(&event)?;
        Ok(())
    }

    pub fn remove(&mut self, id: &PluginId) -> SolarResult<()> {
        self.plugins
            .remove(id)
            .map(|_| ())
            .ok_or_else(|| SolarError::not_found("solar.error.plugin.unknown"))
    }

    #[must_use]
    pub fn ids(&self) -> Vec<&PluginId> {
        self.plugins.keys().collect()
    }

    pub fn call(&self, id: &PluginId, tool: &str, input: &Value) -> SolarResult<Value> {
        let host = self
            .plugins
            .get(id)
            .ok_or_else(|| SolarError::not_found("solar.error.plugin.unknown"))?;
        let descriptor = host
            .manifest()
            .tool(tool)
            .ok_or_else(|| SolarError::not_found("solar.error.plugin.unknown_tool"))?;
        if !CapabilitySet::empty()
            .with(descriptor.requires)
            .is_subset_of(self.policy.granted)
        {
            return Err(SolarError::denied("solar.error.plugin.capability_denied"));
        }
        if size_of(input)? > MAX_INPUT_BYTES {
            return Err(SolarError::limit("solar.error.plugin.input_size"));
        }
        let output = host.invoke(tool, input)?;
        if size_of(&output)? > MAX_OUTPUT_BYTES {
            return Err(SolarError::limit("solar.error.plugin.output_size"));
        }
        Ok(output)
    }
}
