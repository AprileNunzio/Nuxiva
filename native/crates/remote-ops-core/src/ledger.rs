use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::check;
use crate::error::{RemoteError, RemoteResult};
use crate::policy::Effect;
use crate::redact::redact;

type HmacSha256 = Hmac<Sha256>;

pub const MAX_SUMMARY: usize = 400;
const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub seq: u64,
    pub at_ms: u64,
    pub host: String,
    pub user: String,
    pub channel: String,
    pub effect: Effect,
    pub outcome: String,
    pub dry_run: bool,
    pub exit_code: Option<i32>,
    pub summary: String,
    pub prev: String,
    pub mac: String,
}

#[derive(Debug, Clone)]
pub struct Record<'a> {
    pub host: &'a str,
    pub user: &'a str,
    pub channel: &'a str,
    pub effect: Effect,
    pub outcome: &'a str,
    pub dry_run: bool,
    pub exit_code: Option<i32>,
    pub summary: &'a str,
}

pub struct Ledger {
    key: Zeroizing<Vec<u8>>,
    next_seq: u64,
    prev: String,
}

impl std::fmt::Debug for Ledger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ledger")
            .field("next_seq", &self.next_seq)
            .finish_non_exhaustive()
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(
        String::with_capacity(bytes.len().saturating_mul(2)),
        |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        },
    )
}

fn mac_of(key: &[u8], entry: &Entry) -> RemoteResult<String> {
    let mut body = entry.clone();
    body.mac = String::new();
    let bytes = serde_json::to_vec(&body).map_err(|_| RemoteError::Seal)?;
    let mut mac =
        HmacSha256::new_from_slice(key).map_err(|_| RemoteError::Invalid("remote.invalid.key"))?;
    mac.update(&bytes);
    Ok(hex(&mac.finalize().into_bytes()))
}

impl Ledger {
    pub fn new(key: &[u8]) -> RemoteResult<Self> {
        if key.len() < 16 {
            return Err(RemoteError::Invalid("remote.invalid.key"));
        }
        Ok(Self {
            key: Zeroizing::new(key.to_vec()),
            next_seq: 0,
            prev: GENESIS.to_owned(),
        })
    }

    pub fn resume(key: &[u8], lines: &[&str]) -> RemoteResult<Self> {
        let mut ledger = Self::new(key)?;
        let mut seen = 0_u64;
        for line in lines {
            let entry: Entry = serde_json::from_str(line).map_err(|_| RemoteError::Tampered)?;
            if entry.seq != seen || entry.prev != ledger.prev || mac_of(key, &entry)? != entry.mac {
                return Err(RemoteError::Tampered);
            }
            ledger.prev = entry.mac;
            seen = seen.saturating_add(1);
        }
        ledger.next_seq = seen;
        Ok(ledger)
    }

    pub fn append(
        &mut self,
        record: &Record<'_>,
        secrets: &[&[u8]],
        at_ms: u64,
    ) -> RemoteResult<String> {
        let summary: String = redact(record.summary, secrets)
            .chars()
            .take(MAX_SUMMARY)
            .collect();
        let mut entry = Entry {
            seq: self.next_seq,
            at_ms,
            host: check::host(record.host)?,
            user: check::user(record.user)?,
            channel: record.channel.chars().take(24).collect(),
            effect: record.effect,
            outcome: record.outcome.chars().take(24).collect(),
            dry_run: record.dry_run,
            exit_code: record.exit_code,
            summary,
            prev: self.prev.clone(),
            mac: String::new(),
        };
        entry.mac = mac_of(&self.key, &entry)?;
        let line = serde_json::to_string(&entry).map_err(|_| RemoteError::Seal)?;
        self.prev.clone_from(&entry.mac);
        self.next_seq = self.next_seq.saturating_add(1);
        Ok(line)
    }
}
