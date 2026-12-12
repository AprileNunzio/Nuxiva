use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::command::RecordSpec;
use crate::error::RecordError;

const MAX_CONFIG: u64 = 1_048_576;
const MAX_CAMERAS: usize = 128;
const DEFAULT_EVENT_MS: u64 = 30 * 24 * 3_600_000;

const fn default_event_ms() -> u64 {
    DEFAULT_EVENT_MS
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraConfig {
    pub camera: String,
    pub uri: String,
    #[serde(default)]
    pub audio: bool,
    #[serde(default)]
    pub masks: Vec<[u16; 4]>,
    #[serde(default)]
    pub continuous_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub root: String,
    pub status: String,
    pub ffmpeg: String,
    pub segment_s: u32,
    #[serde(default)]
    pub key_file: Option<String>,
    #[serde(default)]
    pub events_file: Option<String>,
    #[serde(default = "default_event_ms")]
    pub event_ms: u64,
    pub quota_bytes: u64,
    pub continuous_ms: u64,
    pub cameras: Vec<CameraConfig>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, RecordError> {
        let meta = fs::metadata(path).map_err(|_| RecordError::Io)?;
        if meta.len() > MAX_CONFIG {
            return Err(RecordError::Io);
        }
        let text = fs::read_to_string(path).map_err(|_| RecordError::Io)?;
        let config: Self = serde_json::from_str(&text).map_err(|_| RecordError::Io)?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), RecordError> {
        if self.cameras.len() > MAX_CAMERAS {
            return Err(RecordError::Camera);
        }
        if !self.status.starts_with('/')
            || self.status.contains("..")
            || !self.ffmpeg.starts_with('/')
        {
            return Err(RecordError::Path);
        }
        if [&self.key_file, &self.events_file]
            .into_iter()
            .flatten()
            .any(|k| !k.starts_with('/') || k.contains(".."))
        {
            return Err(RecordError::Path);
        }
        self.cameras
            .iter()
            .try_for_each(|c| self.spec(c).validate())
    }

    #[must_use]
    pub fn spec(&self, camera: &CameraConfig) -> RecordSpec {
        RecordSpec {
            camera: camera.camera.clone(),
            uri: camera.uri.clone(),
            root: self.root.clone(),
            segment_s: self.segment_s,
            audio: camera.audio,
            masks: camera.masks.clone(),
        }
    }
}
