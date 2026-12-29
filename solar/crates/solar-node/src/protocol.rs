use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::capability::ParamValue;
use crate::ids::NodeId;
use crate::task::DataClass;

pub const MAX_ENVELOPE_BYTES: usize = 64 * 1024;
pub const MAX_BODY_FIELDS: usize = 64;
pub const SUPPORTED_MAJORS: ProtocolWindow = ProtocolWindow { min: 1, max: 1 };

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    Hello,
    PairBegin,
    PairProof,
    PairResult,
    CapabilityReport,
    ProbeRequest,
    ProbeResponse,
    TaskOffer,
    TaskAccept,
    TaskProgress,
    TaskResult,
    TaskCancel,
    StreamOpen,
    StreamData,
    StreamClose,
    EventPublish,
    ConfigUpdate,
    FirmwareOffer,
    FirmwareAck,
    Heartbeat,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub major: u16,
    pub id: u64,
    pub correlation: Option<u64>,
    pub from: NodeId,
    pub to: NodeId,
    pub expires_ms: u64,
    pub counter: u64,
    pub class: DataClass,
    pub kind: MessageKind,
    pub body: BTreeMap<String, ParamValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtocolWindow {
    pub min: u16,
    pub max: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionRefusal {
    pub window: ProtocolWindow,
}

impl ProtocolWindow {
    pub fn negotiate(self, node: Self) -> Result<u16, VersionRefusal> {
        let high = self.max.min(node.max);
        let low = self.min.max(node.min);
        if low <= high {
            Ok(high)
        } else {
            Err(VersionRefusal { window: self })
        }
    }
}

impl Envelope {
    pub fn validate(&self, now_ms: u64) -> SolarResult<()> {
        if self.major < SUPPORTED_MAJORS.min || self.major > SUPPORTED_MAJORS.max {
            return Err(SolarError::invalid("solar.error.node.protocol_version"));
        }
        if self.expires_ms <= now_ms {
            return Err(SolarError::denied("solar.error.node.message_expired"));
        }
        if self.body.len() > MAX_BODY_FIELDS {
            return Err(SolarError::limit("solar.error.node.message_fields"));
        }
        let bad_key = self
            .body
            .keys()
            .any(|k| k.is_empty() || k.len() > 48 || k.chars().any(char::is_control));
        if bad_key {
            return Err(SolarError::invalid("solar.error.node.message_key"));
        }
        Ok(())
    }

    pub fn to_json(&self) -> SolarResult<Vec<u8>> {
        let bytes = serde_json::to_vec(self)
            .map_err(|_| SolarError::invalid("solar.error.node.message_encode"))?;
        bounded(bytes)
    }

    pub fn from_json(bytes: &[u8]) -> SolarResult<Self> {
        check_len(bytes)?;
        serde_json::from_slice(bytes)
            .map_err(|_| SolarError::invalid("solar.error.node.message_format"))
    }

    pub fn to_cbor(&self) -> SolarResult<Vec<u8>> {
        let mut out = Vec::new();
        ciborium::into_writer(self, &mut out)
            .map_err(|_| SolarError::invalid("solar.error.node.message_encode"))?;
        bounded(out)
    }

    pub fn from_cbor(bytes: &[u8]) -> SolarResult<Self> {
        check_len(bytes)?;
        ciborium::de::from_reader_with_recursion_limit(bytes, 16)
            .map_err(|_| SolarError::invalid("solar.error.node.message_format"))
    }
}

fn check_len(bytes: &[u8]) -> SolarResult<()> {
    if bytes.len() > MAX_ENVELOPE_BYTES {
        Err(SolarError::limit("solar.error.node.message_size"))
    } else {
        Ok(())
    }
}

fn bounded(bytes: Vec<u8>) -> SolarResult<Vec<u8>> {
    check_len(&bytes)?;
    Ok(bytes)
}
