use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};
use solar_vault::Vault;

use crate::model::Event;

pub trait Journal: Send {
    fn append(&mut self, seq: u64, at_ms: u64, event: &Event) -> SolarResult<()>;
    fn replay(&self) -> SolarResult<Vec<(u64, u64, Event)>>;
}

#[derive(Debug, Default)]
pub struct MemoryJournal {
    items: Vec<(u64, u64, Event)>,
}

impl Journal for MemoryJournal {
    fn append(&mut self, seq: u64, at_ms: u64, event: &Event) -> SolarResult<()> {
        self.items.push((seq, at_ms, event.clone()));
        Ok(())
    }

    fn replay(&self) -> SolarResult<Vec<(u64, u64, Event)>> {
        Ok(self.items.clone())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    seq: u64,
    at_ms: u64,
    event: Event,
}

#[derive(Debug)]
pub struct FileJournal {
    path: PathBuf,
    vault: Arc<Vault>,
}

const AAD: &[u8] = b"solar.jobs.v1";

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut acc, b| {
        let _ = write!(acc, "{b:02x}");
        acc
    })
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

impl FileJournal {
    #[must_use]
    pub fn new(path: PathBuf, vault: Arc<Vault>) -> Self {
        Self { path, vault }
    }
}

impl Journal for FileJournal {
    fn append(&mut self, seq: u64, at_ms: u64, event: &Event) -> SolarResult<()> {
        let plain = serde_json::to_vec(&Line {
            seq,
            at_ms,
            event: event.clone(),
        })
        .map_err(|e| SolarError::invalid("solar.error.jobs.encode").with_detail(e.to_string()))?;
        let mut text = hex(&self.vault.seal(AAD, &plain)?);
        text.push('\n');
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| SolarError::io("solar.error.jobs.write", &e))?;
        file.write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|e| SolarError::io("solar.error.jobs.write", &e))
    }

    fn replay(&self) -> SolarResult<Vec<(u64, u64, Event)>> {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(SolarError::io("solar.error.jobs.read", &e)),
        };
        let mut out = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let blob = unhex(line).ok_or(SolarError::integrity("solar.error.jobs.corrupt"))?;
            let plain = self.vault.open(AAD, &blob)?;
            let parsed: Line = serde_json::from_slice(&plain).map_err(|e| {
                SolarError::integrity("solar.error.jobs.decode").with_detail(e.to_string())
            })?;
            let expected =
                u64::try_from(index).map_err(|_| SolarError::limit("solar.error.jobs.full"))?;
            if parsed.seq != expected {
                return Err(SolarError::integrity("solar.error.jobs.order"));
            }
            out.push((parsed.seq, parsed.at_ms, parsed.event));
        }
        Ok(out)
    }
}
