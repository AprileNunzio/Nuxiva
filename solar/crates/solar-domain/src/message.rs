use core::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{SolarError, SolarResult};
use crate::id::MessageId;

pub const MAX_TEXT_BYTES: usize = 256 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
    System,
    Tool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct MessageText(String);

impl MessageText {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        if raw.trim().is_empty() {
            return Err(SolarError::invalid("solar.error.message.empty"));
        }
        if raw.len() > MAX_TEXT_BYTES {
            return Err(SolarError::limit("solar.error.message.too_long"));
        }
        if raw.contains('\0') {
            return Err(SolarError::invalid("solar.error.message.nul"));
        }
        Ok(Self(raw.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for MessageText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MessageText({} bytes)", self.0.len())
    }
}

impl Serialize for MessageText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for MessageText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: MessageId,
    pub role: Role,
    pub text: MessageText,
    pub at_ms: u64,
}
