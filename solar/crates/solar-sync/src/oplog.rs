use std::collections::BTreeMap;

use solar_domain::{SolarError, SolarResult};

use crate::device::{DeviceId, DeviceRegistry};

const MAX_VALUE_BYTES: usize = 16 * 1024;
const MAX_KEYS: usize = 100_000;

pub type VersionVector = BTreeMap<DeviceId, u64>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Op {
    pub device: DeviceId,
    pub seq: u64,
    pub at_ms: u64,
    pub key: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct OpLog {
    ops: Vec<Op>,
    state: BTreeMap<String, (u64, DeviceId, Option<String>)>,
}

impl OpLog {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn vector(&self) -> VersionVector {
        let mut v = VersionVector::new();
        for op in &self.ops {
            let slot = v.entry(op.device.clone()).or_insert(0);
            *slot = (*slot).max(op.seq);
        }
        v
    }

    fn known(&self, op: &Op) -> bool {
        self.ops
            .iter()
            .any(|o| o.device == op.device && o.seq == op.seq)
    }

    pub fn apply(&mut self, op: Op, registry: &DeviceRegistry) -> SolarResult<bool> {
        if !registry.is_trusted(&op.device) {
            return Err(SolarError::denied("solar.error.sync.untrusted_device"));
        }
        if op.key.is_empty()
            || op.key.len() > 128
            || op.value.as_ref().is_some_and(|v| v.len() > MAX_VALUE_BYTES)
        {
            return Err(SolarError::invalid("solar.error.sync.op"));
        }
        if self.known(&op) {
            return Ok(false);
        }
        if !self.state.contains_key(&op.key) && self.state.len() >= MAX_KEYS {
            return Err(SolarError::limit("solar.error.sync.too_many_keys"));
        }
        let wins = self
            .state
            .get(&op.key)
            .is_none_or(|(ts, dev, _)| (op.at_ms, &op.device) > (*ts, dev));
        if wins {
            self.state.insert(
                op.key.clone(),
                (op.at_ms, op.device.clone(), op.value.clone()),
            );
        }
        self.ops.push(op);
        Ok(true)
    }

    #[must_use]
    pub fn missing_for(&self, remote: &VersionVector) -> Vec<Op> {
        self.ops
            .iter()
            .filter(|op| remote.get(&op.device).is_none_or(|seen| op.seq > *seen))
            .cloned()
            .collect()
    }

    pub fn merge(&mut self, ops: Vec<Op>, registry: &DeviceRegistry) -> SolarResult<usize> {
        let mut applied = 0usize;
        for op in ops {
            if self.apply(op, registry)? {
                applied = applied.saturating_add(1);
            }
        }
        Ok(applied)
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.state.get(key).and_then(|(_, _, v)| v.as_deref())
    }
}
