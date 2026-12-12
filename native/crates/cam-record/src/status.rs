use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;

use serde::Serialize;

use crate::error::RecordError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraState {
    Recording,
    Retrying,
    Failed,
    Stopped,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct CameraStatus {
    pub state: CameraState,
    pub restarts: u32,
}

#[derive(Debug, Default)]
pub struct Shared {
    cameras: BTreeMap<String, CameraStatus>,
    pub evicted: u64,
    pub kept_bytes: u64,
    pub sealed: u64,
}

impl Shared {
    pub fn set(&mut self, camera: &str, state: CameraState, restarts: u32) {
        self.cameras
            .insert(camera.to_owned(), CameraStatus { state, restarts });
    }

    pub fn forget(&mut self, camera: &str) {
        self.cameras.remove(camera);
    }

    pub fn write(&self, path: &Path, now_ms: u64) -> Result<(), RecordError> {
        let body = serde_json::json!({
            "updated_ms": now_ms,
            "cameras": self.cameras,
            "evicted": self.evicted,
            "kept_bytes": self.kept_bytes,
            "sealed": self.sealed,
        });
        let tmp = path.with_extension("tmp");
        let mut file = fs::File::create(&tmp).map_err(|_| RecordError::Io)?;
        file.write_all(body.to_string().as_bytes())
            .map_err(|_| RecordError::Io)?;
        file.sync_all().map_err(|_| RecordError::Io)?;
        fs::rename(&tmp, path).map_err(|_| RecordError::Io)
    }
}
