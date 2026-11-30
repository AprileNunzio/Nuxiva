use serde::{Deserialize, Serialize};

use crate::error::{ConsentError, ConsentResult};

pub const MAX_PART_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Who {
    pub principal: String,
    pub device: String,
    #[serde(default)]
    pub voice: Option<String>,
}

fn part_ok(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_PART_BYTES
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':' | b'@'))
}

impl Who {
    pub fn validate(&self) -> ConsentResult<()> {
        if !part_ok(&self.principal) {
            return Err(ConsentError::Invalid("principal"));
        }
        if !part_ok(&self.device) {
            return Err(ConsentError::Invalid("device"));
        }
        if self.voice.as_deref().is_some_and(|v| !part_ok(v)) {
            return Err(ConsentError::Invalid("voice"));
        }
        Ok(())
    }

    #[must_use]
    pub fn may_decide(&self, asker: &Self) -> bool {
        self.principal == asker.principal
            && self.device == asker.device
            && asker
                .voice
                .as_deref()
                .is_none_or(|v| self.voice.as_deref() == Some(v))
    }

    pub(crate) fn feed(&self, hasher: &mut blake3::Hasher) {
        for part in [
            self.principal.as_str(),
            self.device.as_str(),
            self.voice.as_deref().unwrap_or(""),
        ] {
            hasher.update(part.as_bytes());
            hasher.update(&[0]);
        }
    }
}
