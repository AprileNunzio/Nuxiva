use std::collections::BTreeMap;

use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_domain::{SolarError, SolarResult};
use solar_node::{NodeId, signing};

const DOMAIN: &str = "nuxiva.measures.v1";
const MAX_MEASURES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeasureKey {
    CpuScore,
    FreeMemMib,
    GpuScore,
    GpuVramMib,
    TokensPerSecond,
    NoiseFloorDb,
    LatencyMs,
    LossPermille,
    Uptime,
    TempC,
    BatteryPct,
    LoadPermille,
}

impl MeasureKey {
    const fn code(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measure {
    pub value: u32,
    pub low: u32,
    pub high: u32,
}

impl Measure {
    #[must_use]
    pub const fn exact(value: u32) -> Self {
        Self {
            value,
            low: value,
            high: value,
        }
    }

    #[must_use]
    pub const fn valid(&self) -> bool {
        self.low <= self.value && self.value <= self.high
    }

    #[must_use]
    pub const fn pessimistic_low(&self) -> u32 {
        self.low
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasurementReport {
    pub node: NodeId,
    pub at_ms: u64,
    pub measures: BTreeMap<MeasureKey, Measure>,
    pub signature: [u8; 64],
}

impl MeasurementReport {
    fn payload(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(self.node.as_bytes());
        out.extend_from_slice(&self.at_ms.to_le_bytes());
        for (key, measure) in &self.measures {
            out.push(key.code());
            out.extend_from_slice(&measure.value.to_le_bytes());
            out.extend_from_slice(&measure.low.to_le_bytes());
            out.extend_from_slice(&measure.high.to_le_bytes());
        }
        out
    }

    pub fn sign(
        key: &SigningKey,
        at_ms: u64,
        measures: BTreeMap<MeasureKey, Measure>,
    ) -> SolarResult<Self> {
        if measures.len() > MAX_MEASURES || !measures.values().all(Measure::valid) {
            return Err(SolarError::invalid("solar.error.router.measures"));
        }
        let mut report = Self {
            node: NodeId::from_public_key(key.verifying_key().as_bytes()),
            at_ms,
            measures,
            signature: [0; 64],
        };
        report.signature = signing::sign(DOMAIN, key, &report.payload());
        Ok(report)
    }

    pub fn verify(&self, key: &VerifyingKey) -> SolarResult<()> {
        if self.node != NodeId::from_public_key(key.as_bytes()) {
            return Err(SolarError::integrity("solar.error.node.id_mismatch"));
        }
        if self.measures.len() > MAX_MEASURES || !self.measures.values().all(Measure::valid) {
            return Err(SolarError::invalid("solar.error.router.measures"));
        }
        signing::verify(DOMAIN, key, &self.payload(), &self.signature)
    }

    #[must_use]
    pub fn value(&self, key: MeasureKey) -> Option<u32> {
        self.measures.get(&key).map(|m| m.value)
    }

    #[must_use]
    pub fn floor(&self, key: MeasureKey) -> Option<u32> {
        self.measures.get(&key).map(Measure::pessimistic_low)
    }
}
