use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ed25519_dalek::{SigningKey, VerifyingKey};
use solar_audit::{Chain, Entry, Verdict, hex, verify};
use solar_domain::{Entropy, SolarError, SolarResult};

use crate::fsutil::{private, read_optional};

const LOG: &str = "audit.log";
const KEY: &str = "audit.key";

#[derive(Debug)]
pub struct AuditLog {
    chain: Chain,
    entries: Vec<Entry>,
    path: PathBuf,
    key: VerifyingKey,
    corrupt: bool,
}

pub type SharedAudit = Arc<Mutex<AuditLog>>;

pub fn lock(audit: &SharedAudit) -> MutexGuard<'_, AuditLog> {
    audit.lock().unwrap_or_else(PoisonError::into_inner)
}

fn load_key(dir: &Path, entropy: &dyn Entropy) -> SolarResult<SigningKey> {
    if let Some(raw) = read_optional(&dir.join(KEY))? {
        let text =
            String::from_utf8(raw).map_err(|_| SolarError::integrity("solar.error.audit.key"))?;
        let bytes = hex::decode(text.trim())
            .and_then(|b| <[u8; 32]>::try_from(b).ok())
            .ok_or_else(|| SolarError::integrity("solar.error.audit.key"))?;
        return Ok(SigningKey::from_bytes(&bytes));
    }
    let mut seed = [0u8; 32];
    entropy.fill(&mut seed)?;
    let path = dir.join(KEY);
    std::fs::write(&path, hex::encode(&seed))
        .map_err(|e| SolarError::io("solar.error.audit.write", &e))?;
    private(&path)?;
    Ok(SigningKey::from_bytes(&seed))
}

impl AuditLog {
    pub fn open(dir: &Path, entropy: &dyn Entropy) -> SolarResult<Self> {
        let signing = load_key(dir, entropy)?;
        let path = dir.join(LOG);
        let raw = read_optional(&path)?.unwrap_or_default();
        let text = String::from_utf8_lossy(&raw);
        let mut corrupt = false;
        let mut entries = Vec::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            match serde_json::from_str::<Entry>(line) {
                Ok(entry) => entries.push(entry),
                Err(_) => corrupt = true,
            }
        }
        let key = signing.verifying_key();
        let chain = Chain::resume(signing, entries.last());
        Ok(Self {
            chain,
            entries,
            path,
            key,
            corrupt,
        })
    }

    pub fn record(&mut self, ts_ms: u64, actor: &str, action: &str, target: &str) {
        let entry = self.chain.append(ts_ms, actor, action, target);
        let line = serde_json::to_string(&entry).unwrap_or_default();
        let written = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut file| {
                file.write_all(line.as_bytes())?;
                file.write_all(b"\n")?;
                file.sync_data()
            });
        if let Err(e) = written {
            eprintln!("{}", SolarError::io("solar.error.audit.write", &e).key());
        }
        self.entries.push(entry);
    }

    #[must_use]
    pub fn verdict(&self) -> Verdict {
        let mut verdict = verify(&self.entries, &self.key);
        if self.corrupt {
            verdict.ok = false;
        }
        verdict
    }

    #[must_use]
    pub fn recent(&self, count: usize) -> &[Entry] {
        let start = self.entries.len().saturating_sub(count);
        self.entries.get(start..).unwrap_or_default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}
