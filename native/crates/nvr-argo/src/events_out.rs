use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use nuxiva_nvr_core::valid_id;

use crate::error::{ArgoError, ArgoResult};
use crate::keys::write_private;

const KEEP_MS: u64 = 48 * 3_600_000;
const PER_CAMERA: usize = 500;

#[derive(Debug)]
pub struct EventsOut {
    path: PathBuf,
    times: BTreeMap<String, Vec<u64>>,
}

impl EventsOut {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        let times = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Self { path, times }
    }

    pub fn record(&mut self, camera: &str, at_ms: u64, now_ms: u64) -> ArgoResult<()> {
        if !valid_id(camera) {
            return Err(ArgoError::Config);
        }
        if let Some(fresh) = fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str::<BTreeMap<String, Vec<u64>>>(&t).ok())
        {
            self.times = fresh;
        }
        let list = self.times.entry(camera.to_owned()).or_default();
        if list.last() != Some(&at_ms) {
            list.push(at_ms);
        }
        list.retain(|t| now_ms.saturating_sub(*t) <= KEEP_MS);
        if list.len() > PER_CAMERA {
            let excess = list.len().saturating_sub(PER_CAMERA);
            list.drain(..excess);
        }
        let body = serde_json::to_vec(&self.times).map_err(|_| ArgoError::Io)?;
        write_private(&self.path, &body)
    }
}
