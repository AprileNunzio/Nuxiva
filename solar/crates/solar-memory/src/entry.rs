use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

pub const MAX_TEXT_BYTES: usize = 16 * 1024;
pub const MAX_REVISIONS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryLevel {
    Session,
    Project,
    User,
    Organization,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MemoryKey(String);

impl MemoryKey {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        let valid = (1..=64).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
            && !raw.starts_with(['-', '_']);
        if valid {
            Ok(Self(raw.to_owned()))
        } else {
            Err(SolarError::invalid("solar.error.memory.key"))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for MemoryKey {
    type Error = SolarError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<MemoryKey> for String {
    fn from(value: MemoryKey) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MemoryText(String);

impl MemoryText {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        if raw.trim().is_empty() {
            return Err(SolarError::invalid("solar.error.memory.empty"));
        }
        if raw.len() > MAX_TEXT_BYTES {
            return Err(SolarError::limit("solar.error.memory.too_long"));
        }
        let hostile = raw.chars().any(|c| {
            (c.is_control() && !matches!(c, '\n' | '\t'))
                || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
        });
        if hostile {
            return Err(SolarError::invalid("solar.error.memory.forbidden_char"));
        }
        Ok(Self(raw.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for MemoryText {
    type Error = SolarError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<MemoryText> for String {
    fn from(value: MemoryText) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub number: u32,
    pub at_ms: u64,
    pub text: MemoryText,
}
