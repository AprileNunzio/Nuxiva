use serde_json::Value;
use solar_domain::{SolarError, SolarResult};

pub const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Topic(String);

impl Topic {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        let valid = (3..=64).contains(&raw.len())
            && raw.contains('.')
            && !raw.starts_with('.')
            && !raw.ends_with('.')
            && !raw.contains("..")
            && raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_'));
        if valid {
            Ok(Self(raw.to_owned()))
        } else {
            Err(SolarError::invalid("solar.error.event.topic"))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    topic: Topic,
    version: u16,
    at_ms: u64,
    payload: Value,
}

impl Event {
    pub fn new(topic: Topic, version: u16, at_ms: u64, payload: Value) -> SolarResult<Self> {
        let size = serde_json::to_vec(&payload)
            .map_err(|_| SolarError::invalid("solar.error.event.payload"))?
            .len();
        if size > MAX_PAYLOAD_BYTES {
            return Err(SolarError::limit("solar.error.event.payload_size"));
        }
        Ok(Self {
            topic,
            version,
            at_ms,
            payload,
        })
    }

    #[must_use]
    pub const fn topic(&self) -> &Topic {
        &self.topic
    }

    #[must_use]
    pub const fn version(&self) -> u16 {
        self.version
    }

    #[must_use]
    pub const fn at_ms(&self) -> u64 {
        self.at_ms
    }

    #[must_use]
    pub const fn payload(&self) -> &Value {
        &self.payload
    }
}
