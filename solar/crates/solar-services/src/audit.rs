use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

const FILE: &str = "audit.log";
const MAX_SUBJECT: usize = 64;
const MAX_LINE: usize = 512;
const GENESIS: [u8; 32] = [0u8; 32];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub seq: u64,
    pub ts: u64,
    pub event: String,
    pub subject: String,
    pub prev: String,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Chain {
    pub valid: bool,
    pub entries: u64,
    pub broken_at: Option<u64>,
}

#[derive(Debug)]
pub struct AuditLog {
    path: PathBuf,
    key: [u8; 32],
    last: [u8; 32],
    seq: u64,
}

#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        use core::fmt::Write;
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[must_use]
pub fn clean(subject: &str) -> String {
    let kept: String = subject
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@' | ':'))
        .take(MAX_SUBJECT)
        .collect();
    if kept.is_empty() {
        "-".to_owned()
    } else {
        kept
    }
}

fn digest(key: &[u8; 32], prev: &str, seq: u64, ts: u64, event: &str, subject: &str) -> String {
    let mut hasher = blake3::Hasher::new_keyed(key);
    for part in [prev, &seq.to_string(), &ts.to_string(), event, subject] {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

fn parse(text: &str) -> Vec<Result<Entry, ()>> {
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_str::<Entry>(line).map_err(|_| ()))
        .collect()
}

fn check(key: &[u8; 32], text: &str) -> (Chain, Vec<Entry>) {
    let mut prev = hex(&GENESIS);
    let mut good = Vec::new();
    let mut broken = None;
    let rows = parse(text);
    let total = rows.len() as u64;
    for (index, row) in rows.into_iter().enumerate() {
        let position = index as u64;
        let Ok(entry) = row else {
            broken.get_or_insert(position);
            continue;
        };
        let expected = digest(key, &prev, position, entry.ts, &entry.event, &entry.subject);
        if entry.seq != position || entry.prev != prev || entry.hash != expected {
            broken.get_or_insert(position);
        }
        prev.clone_from(&entry.hash);
        good.push(entry);
    }
    (
        Chain {
            valid: broken.is_none(),
            entries: total,
            broken_at: broken,
        },
        good,
    )
}

impl AuditLog {
    pub fn open(dir: &std::path::Path, key: [u8; 32]) -> SolarResult<Self> {
        let path = dir.join(FILE);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(SolarError::io("solar.error.services.audit_read", &e)),
        };
        let (chain, entries) = check(&key, &text);
        let last = entries
            .last()
            .and_then(|e| unhex32(&e.hash))
            .unwrap_or(GENESIS);
        Ok(Self {
            path,
            key,
            last,
            seq: chain.entries,
        })
    }

    pub fn record(&mut self, now_ms: u64, event: &str, subject: &str) -> SolarResult<()> {
        let subject = clean(subject);
        let event = clean(event);
        let prev = hex(&self.last);
        let hash = digest(&self.key, &prev, self.seq, now_ms, &event, &subject);
        let entry = Entry {
            seq: self.seq,
            ts: now_ms,
            event,
            subject,
            prev,
            hash: hash.clone(),
        };
        let mut line = serde_json::to_string(&entry)
            .map_err(|_| SolarError::invalid("solar.error.services.audit"))?;
        if line.len() > MAX_LINE {
            return Err(SolarError::limit("solar.error.services.audit"));
        }
        line.push('\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut file| {
                file.write_all(line.as_bytes())
                    .and_then(|()| file.sync_data())
            })
            .map_err(|e| SolarError::io("solar.error.services.audit_write", &e))?;
        self.last = unhex32(&hash).unwrap_or(GENESIS);
        self.seq = self.seq.saturating_add(1);
        Ok(())
    }

    pub fn verify(&self) -> SolarResult<Chain> {
        Ok(self.snapshot(0)?.0)
    }

    pub fn snapshot(&self, tail: usize) -> SolarResult<(Chain, Vec<Entry>)> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(SolarError::io("solar.error.services.audit_read", &e)),
        };
        let (chain, mut entries) = check(&self.key, &text);
        let skip = entries.len().saturating_sub(tail);
        entries.drain(..skip);
        Ok((chain, entries))
    }

    #[must_use]
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

fn unhex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (slot, pair) in out.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        *slot = u8::from_str_radix(core::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}

#[must_use]
pub fn verify_text(key: &[u8; 32], text: &str) -> Chain {
    check(key, text).0
}
