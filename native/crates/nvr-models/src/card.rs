use nuxiva_nvr_calibrate::ModelClass;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const ALLOWED_LICENSES: [&str; 6] = [
    "Apache-2.0",
    "MIT",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Nuxiva-Proprietary",
];
const MAX_TEXT: usize = 256;
const MAX_CLASSES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelError {
    License,
    Hash,
    Field,
    Duplicate,
    Integrity,
}

impl ModelError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::License => "nvr.model.license",
            Self::Hash => "nvr.model.hash",
            Self::Field => "nvr.model.field",
            Self::Duplicate => "nvr.model.duplicate",
            Self::Integrity => "nvr.model.integrity",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelCard {
    pub name: String,
    pub version: String,
    pub license: String,
    pub source: String,
    pub sha256: String,
    pub dataset: String,
    pub classes: Vec<String>,
    pub input_width: u16,
    pub input_height: u16,
    pub class: ModelClass,
    pub quantized: bool,
}

#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(data) {
        out.push(char::from(
            DIGITS.get(usize::from(byte >> 4)).copied().unwrap_or(b'0'),
        ));
        out.push(char::from(
            DIGITS
                .get(usize::from(byte & 0x0f))
                .copied()
                .unwrap_or(b'0'),
        ));
    }
    out
}

#[must_use]
pub fn license_allowed(license: &str) -> bool {
    ALLOWED_LICENSES.contains(&license)
}

fn text_ok(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_TEXT && !value.chars().any(char::is_control)
}

impl ModelCard {
    pub fn validate(&self) -> Result<(), ModelError> {
        if !license_allowed(&self.license) {
            return Err(ModelError::License);
        }
        let hash_ok = self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !hash_ok {
            return Err(ModelError::Hash);
        }
        let fields_ok = [&self.name, &self.version, &self.source, &self.dataset]
            .into_iter()
            .all(|v| text_ok(v))
            && !self.classes.is_empty()
            && self.classes.len() <= MAX_CLASSES
            && self.classes.iter().all(|c| text_ok(c))
            && self.input_width > 0
            && self.input_height > 0;
        if fields_ok {
            Ok(())
        } else {
            Err(ModelError::Field)
        }
    }

    pub fn verify(&self, weights: &[u8]) -> Result<(), ModelError> {
        if sha256_hex(weights) == self.sha256 {
            Ok(())
        } else {
            Err(ModelError::Integrity)
        }
    }
}
