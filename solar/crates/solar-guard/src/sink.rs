use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use solar_domain::{SolarError, SolarResult};
use solar_vault::Vault;

use crate::audit::{AuditEntry, GENESIS};

pub trait AuditSink: Send {
    fn append(&mut self, entry: &AuditEntry) -> SolarResult<()>;
}

#[derive(Debug, Default)]
pub struct MemorySink {
    pub entries: Vec<AuditEntry>,
}

impl AuditSink for MemorySink {
    fn append(&mut self, entry: &AuditEntry) -> SolarResult<()> {
        self.entries.push(entry.clone());
        Ok(())
    }
}

#[derive(Debug)]
pub struct FileSink {
    path: PathBuf,
    vault: Arc<Vault>,
}

const AAD: &[u8] = b"solar.audit.v1";

fn hex(bytes: &[u8]) -> String {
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

impl FileSink {
    #[must_use]
    pub fn new(path: PathBuf, vault: Arc<Vault>) -> Self {
        Self { path, vault }
    }
}

impl AuditSink for FileSink {
    fn append(&mut self, entry: &AuditEntry) -> SolarResult<()> {
        let plain = serde_json::to_vec(entry).map_err(|e| {
            SolarError::invalid("solar.error.audit.encode").with_detail(e.to_string())
        })?;
        let mut line = hex(&self.vault.seal(AAD, &plain)?);
        line.push('\n');
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| SolarError::io("solar.error.audit.write", &e))?;
        file.write_all(line.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|e| SolarError::io("solar.error.audit.write", &e))
    }
}

pub fn read_file_entries(
    path: &std::path::Path,
    vault: &Vault,
) -> SolarResult<(Vec<AuditEntry>, [u8; 32])> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Vec::new(), GENESIS)),
        Err(e) => return Err(SolarError::io("solar.error.audit.read", &e)),
    };
    let mut entries = Vec::new();
    for line in text.lines() {
        let blob = unhex(line).ok_or(SolarError::integrity("solar.error.audit.broken"))?;
        let plain = vault.open(AAD, &blob)?;
        entries.push(serde_json::from_slice::<AuditEntry>(&plain).map_err(|e| {
            SolarError::integrity("solar.error.audit.decode").with_detail(e.to_string())
        })?);
    }
    let tip = crate::audit::verify_entries(&entries)?;
    Ok((entries, tip))
}
