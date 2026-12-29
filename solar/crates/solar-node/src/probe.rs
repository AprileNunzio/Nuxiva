use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::task::Budget;

pub const PROBE_SCHEMA: &str = "probe/1";
const MAX_PROBE_BYTES: usize = 4 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeKind {
    CpuBench,
    MemoryFree,
    GpuInference,
    AudioNoiseFloor,
    AudioToneResponse,
    DisplayInfo,
    SensorSample,
    NetworkLatency,
    Reliability,
    ActuatorSelfTest,
}

impl ProbeKind {
    #[must_use]
    pub const fn needs_consent(self) -> bool {
        matches!(self, Self::ActuatorSelfTest)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeDefinition {
    pub schema: String,
    pub id: String,
    pub kind: ProbeKind,
    pub budget: Budget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeRequest {
    pub definition: ProbeDefinition,
    pub consent: bool,
}

impl ProbeDefinition {
    pub fn parse(bytes: &[u8]) -> SolarResult<Self> {
        if bytes.len() > MAX_PROBE_BYTES {
            return Err(SolarError::limit("solar.error.node.probe_size"));
        }
        let probe: Self = serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.node.probe_format"))?;
        let valid_id = !probe.id.is_empty()
            && probe.id.len() <= 48
            && probe
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.');
        if probe.schema != PROBE_SCHEMA || !valid_id {
            return Err(SolarError::invalid("solar.error.node.probe_schema"));
        }
        Ok(probe)
    }
}

impl ProbeRequest {
    pub fn authorize(&self, allowed: &[ProbeKind], battery_ok: bool) -> SolarResult<()> {
        if !allowed.contains(&self.definition.kind) {
            return Err(SolarError::denied("solar.error.node.probe_not_allowed"));
        }
        if self.definition.kind.needs_consent() && !self.consent {
            return Err(SolarError::denied("solar.error.node.probe_consent"));
        }
        if !battery_ok {
            return Err(SolarError::denied("solar.error.node.probe_power"));
        }
        Ok(())
    }
}
