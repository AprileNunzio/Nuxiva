use std::collections::{BTreeMap, BTreeSet};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::check;
use crate::error::{RemoteError, RemoteResult};
use crate::seal::{Sealed, Sealer};

pub const MAX_HOSTS: usize = 512;
pub const MAX_PER_HOST: usize = 4;
const SSH_B64_LEN: usize = 43;
const SNAPSHOT_AAD: &[u8] = b"nuxiva.remote-ops.pins.snapshot.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Trusted,
    Unknown,
    Mismatch,
}

#[must_use]
pub fn ssh_fingerprint(public_blob: &[u8]) -> String {
    format!(
        "SHA256:{}",
        STANDARD_NO_PAD.encode(Sha256::digest(public_blob))
    )
}

#[must_use]
pub fn tls_fingerprint(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    let hex = digest.iter().fold(String::with_capacity(64), |mut out, b| {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
        out
    });
    format!("sha256:{hex}")
}

pub fn normalize(raw: &str) -> RemoteResult<String> {
    let text = raw.trim();
    if let Some(body) = text.strip_prefix("SHA256:") {
        let ok = body.len() == SSH_B64_LEN
            && body
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'));
        return if ok {
            Ok(format!("SHA256:{body}"))
        } else {
            Err(RemoteError::Invalid("remote.invalid.fingerprint"))
        };
    }
    let body = text
        .get(..7)
        .filter(|head| head.eq_ignore_ascii_case("sha256:"))
        .and_then(|_| text.get(7..))
        .unwrap_or(text);
    let hex: String = body
        .chars()
        .filter(|c| *c != ':')
        .collect::<String>()
        .to_ascii_lowercase();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(format!("sha256:{hex}"))
    } else {
        Err(RemoteError::Invalid("remote.invalid.fingerprint"))
    }
}

fn key(host: &str, port: u32) -> RemoteResult<String> {
    let host = check::host(host)?;
    let port = check::port(port)?;
    Ok(format!("{host}:{port}"))
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PinBook {
    pins: BTreeMap<String, BTreeSet<String>>,
}

impl PinBook {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pin(&mut self, host: &str, port: u32, fingerprint: &str) -> RemoteResult<()> {
        let key = key(host, port)?;
        let fingerprint = normalize(fingerprint)?;
        if !self.pins.contains_key(&key) && self.pins.len() >= MAX_HOSTS {
            return Err(RemoteError::Full);
        }
        let slot = self.pins.entry(key).or_default();
        if !slot.contains(&fingerprint) && slot.len() >= MAX_PER_HOST {
            return Err(RemoteError::Full);
        }
        slot.insert(fingerprint);
        Ok(())
    }

    pub fn replace(&mut self, host: &str, port: u32, fingerprint: &str) -> RemoteResult<()> {
        let key = key(host, port)?;
        let fingerprint = normalize(fingerprint)?;
        self.pins.insert(key, BTreeSet::from([fingerprint]));
        Ok(())
    }

    pub fn forget(&mut self, host: &str, port: u32) -> RemoteResult<()> {
        self.pins
            .remove(&key(host, port)?)
            .map(|_| ())
            .ok_or(RemoteError::Unknown)
    }

    pub fn verify(&self, host: &str, port: u32, fingerprint: &str) -> RemoteResult<Verdict> {
        let key = key(host, port)?;
        let fingerprint = normalize(fingerprint)?;
        let Some(slot) = self.pins.get(&key) else {
            return Ok(Verdict::Unknown);
        };
        let hit = slot
            .iter()
            .fold(false, |found, pinned| found | same(pinned, &fingerprint));
        Ok(if hit {
            Verdict::Trusted
        } else {
            Verdict::Mismatch
        })
    }

    #[must_use]
    pub fn list(&self) -> Vec<(String, Vec<String>)> {
        self.pins
            .iter()
            .map(|(k, v)| (k.clone(), v.iter().cloned().collect()))
            .collect()
    }

    pub fn snapshot(&self, sealer: &Sealer) -> RemoteResult<Vec<u8>> {
        let plain = serde_json::to_vec(self).map_err(|_| RemoteError::Seal)?;
        let sealed = sealer.seal(&plain, SNAPSHOT_AAD)?;
        serde_json::to_vec(&sealed).map_err(|_| RemoteError::Seal)
    }

    pub fn restore(sealer: &Sealer, bytes: &[u8]) -> RemoteResult<Self> {
        let sealed: Sealed = serde_json::from_slice(bytes).map_err(|_| RemoteError::Tampered)?;
        let plain = sealer.open(&sealed, SNAPSHOT_AAD)?;
        let book: Self =
            serde_json::from_slice(plain.as_slice()).map_err(|_| RemoteError::Tampered)?;
        if book.pins.len() > MAX_HOSTS || book.pins.values().any(|s| s.len() > MAX_PER_HOST) {
            return Err(RemoteError::Tampered);
        }
        Ok(book)
    }
}
