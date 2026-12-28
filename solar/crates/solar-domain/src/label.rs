use core::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{SolarError, SolarResult};

pub const MAX_LABEL_CHARS: usize = 64;
const MAX_SLUG_CHARS: usize = 40;
const FORBIDDEN: [char; 10] = ['<', '>', '"', '\'', '\\', '/', '|', '?', '*', ':'];

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Label(String);

fn hostile(c: char) -> bool {
    c.is_control()
        || FORBIDDEN.contains(&c)
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

impl Label {
    pub fn parse(raw: &str) -> SolarResult<Self> {
        let text = raw.trim();
        if text.is_empty() {
            return Err(SolarError::invalid("solar.error.label.empty"));
        }
        if text.chars().count() > MAX_LABEL_CHARS {
            return Err(SolarError::limit("solar.error.label.too_long"));
        }
        if text.chars().any(hostile) {
            return Err(SolarError::invalid("solar.error.label.forbidden_char"));
        }
        Ok(Self(text.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn slug(&self) -> String {
        let mut out = String::new();
        let mut pending_dash = false;
        for c in self.0.chars() {
            if c.is_ascii_alphanumeric() {
                if pending_dash && !out.is_empty() {
                    out.push('-');
                }
                pending_dash = false;
                out.push(c.to_ascii_lowercase());
            } else {
                pending_dash = true;
            }
            if out.len() >= MAX_SLUG_CHARS {
                break;
            }
        }
        if out.is_empty() {
            "project".to_owned()
        } else {
            out
        }
    }
}

impl fmt::Debug for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Label({:?})", self.0)
    }
}

impl Serialize for Label {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Label {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}
