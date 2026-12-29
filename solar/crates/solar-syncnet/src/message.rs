use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};
use solar_sync::{DeviceId, Op, VersionVector};
use solar_wire::{Class, Frame};

const MAX_OPS_PER_MESSAGE: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireOp {
    pub device: String,
    pub seq: u64,
    pub at_ms: u64,
    pub key: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    Vector { entries: BTreeMap<String, u64> },
    Ops { ops: Vec<WireOp> },
    Done,
}

impl From<&Op> for WireOp {
    fn from(op: &Op) -> Self {
        Self {
            device: op.device.as_str().to_owned(),
            seq: op.seq,
            at_ms: op.at_ms,
            key: op.key.clone(),
            value: op.value.clone(),
        }
    }
}

impl WireOp {
    pub fn into_op(self) -> SolarResult<Op> {
        Ok(Op {
            device: DeviceId::parse(&self.device)?,
            seq: self.seq,
            at_ms: self.at_ms,
            key: self.key,
            value: self.value,
        })
    }
}

impl Message {
    #[must_use]
    pub fn vector(vector: &VersionVector) -> Self {
        Self::Vector {
            entries: vector
                .iter()
                .map(|(d, n)| (d.as_str().to_owned(), *n))
                .collect(),
        }
    }

    #[must_use]
    pub fn ops(ops: &[Op]) -> Vec<Self> {
        ops.chunks(MAX_OPS_PER_MESSAGE)
            .map(|chunk| Self::Ops {
                ops: chunk.iter().map(WireOp::from).collect(),
            })
            .collect()
    }

    pub fn to_frame(&self, id: u64) -> SolarResult<Vec<u8>> {
        let payload = serde_json::to_vec(self)
            .map_err(|_| SolarError::invalid("solar.error.syncnet.encode"))?;
        Frame {
            class: Class::Bulk,
            id,
            payload,
        }
        .encode()
    }

    pub fn from_frame(frame: &Frame) -> SolarResult<Self> {
        serde_json::from_slice(&frame.payload)
            .map_err(|_| SolarError::invalid("solar.error.syncnet.decode"))
    }

    pub fn into_vector(self) -> SolarResult<VersionVector> {
        let Self::Vector { entries } = self else {
            return Err(SolarError::invalid("solar.error.syncnet.unexpected"));
        };
        entries
            .into_iter()
            .map(|(device, n)| Ok((DeviceId::parse(&device)?, n)))
            .collect()
    }
}
