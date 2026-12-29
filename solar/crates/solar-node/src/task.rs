use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::capability::CapabilityId;

pub const TASK_SCHEMA: &str = "task/1";
const MAX_TASK_BYTES: usize = 8 * 1024;
const MAX_REQUIRES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    Transcription,
    Synthesis,
    Reasoning,
    Vision,
    DeviceCommand,
    Indexing,
    Build,
    Test,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataClass {
    Public,
    Personal,
    Confidential,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub time_ms: u32,
    pub energy_mj: u32,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferences {
    pub local_only: bool,
    pub quality: u8,
    pub speed: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub schema: String,
    pub kind: TaskKind,
    pub requires: Vec<CapabilityId>,
    pub min_memory_mib: u32,
    pub max_latency_ms: u32,
    pub data: DataClass,
    pub requester: String,
    pub budget: Budget,
    pub prefer: Preferences,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near_zone: Option<String>,
}

impl Task {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_TASK_BYTES {
            return Err(SolarError::limit("solar.error.node.task_size"));
        }
        let task: Self = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.node.task_format"))?;
        if task.schema != TASK_SCHEMA {
            return Err(SolarError::invalid("solar.error.node.task_schema"));
        }
        if task.requires.len() > MAX_REQUIRES || task.prefer.quality > 10 || task.prefer.speed > 10
        {
            return Err(SolarError::invalid("solar.error.node.task_fields"));
        }
        Ok(task)
    }
}
