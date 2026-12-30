use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};
use solar_memory::MemoryStore;
use solar_sync::DeviceId;

use crate::replica::Standby;

const MAX_NODES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeEntry {
    pub id: String,
    pub trusted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoordinatorState {
    pub memory: MemoryStore,
    pub nodes: Vec<NodeEntry>,
}

impl CoordinatorState {
    fn check(&self) -> SolarResult<()> {
        if self.nodes.len() > MAX_NODES {
            return Err(SolarError::limit("solar.error.standby.too_many_nodes"));
        }
        for node in &self.nodes {
            DeviceId::parse(&node.id)?;
        }
        Ok(())
    }

    pub fn encode(&self) -> SolarResult<Vec<u8>> {
        self.check()?;
        serde_json::to_vec(self).map_err(|e| {
            SolarError::invalid("solar.error.standby.encode").with_detail(e.to_string())
        })
    }

    pub fn decode(bytes: &[u8]) -> SolarResult<Self> {
        let state: Self = serde_json::from_slice(bytes).map_err(|e| {
            SolarError::invalid("solar.error.standby.decode").with_detail(e.to_string())
        })?;
        state.check()?;
        Ok(state)
    }
}

pub fn promote_state(standby: &mut Standby) -> SolarResult<(u64, CoordinatorState)> {
    let (epoch, bytes) = standby.promote()?;
    Ok((epoch, CoordinatorState::decode(&bytes)?))
}
