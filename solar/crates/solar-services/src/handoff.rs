use std::collections::BTreeMap;

use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;
use solar_domain::{SolarError, SolarResult};

pub const LINK_PORT: u16 = 8080;
const CONTEXT: &[u8] = b"nuxiva-solar-link-v1";
const AUDIENCE: &str = "solar";
const MAX_LIFETIME_MS: u64 = 120_000;
const MAX_SEEN: usize = 1024;
const MAX_NAME: usize = 64;

type Mac256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Enter,
    Grant,
    Revoke,
    Audit,
    Metrics,
    Backup,
    Restore,
    Verify,
}

impl Kind {
    const fn label(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Grant => "grant",
            Self::Revoke => "revoke",
            Self::Audit => "audit",
            Self::Metrics => "metrics",
            Self::Backup => "backup",
            Self::Restore => "restore",
            Self::Verify => "verify",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claims {
    aud: String,
    exp: u64,
    n: String,
    pub k: Kind,
    pub uid: String,
    pub name: String,
}

#[derive(Debug)]
pub struct Handoff {
    key: [u8; 32],
    seen: BTreeMap<String, u64>,
}

pub(crate) fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let digits = core::str::from_utf8(pair).ok()?;
            u8::from_str_radix(digits, 16).ok()
        })
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        use core::fmt::Write;
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub fn key_from_hex(text: &str) -> SolarResult<[u8; 32]> {
    unhex(text.trim())
        .and_then(|bytes| <[u8; 32]>::try_from(bytes.as_slice()).ok())
        .ok_or(SolarError::invalid("solar.error.services.link_key"))
}

fn denied() -> SolarError {
    SolarError::denied("solar.error.services.handoff")
}

#[must_use]
pub fn valid_uid(uid: &str) -> bool {
    !uid.is_empty()
        && uid.len() <= MAX_NAME
        && uid
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'@'))
}

impl Handoff {
    #[must_use]
    pub const fn new(key: [u8; 32]) -> Self {
        Self {
            key,
            seen: BTreeMap::new(),
        }
    }

    fn mac(&self, payload: &[u8]) -> SolarResult<Mac256> {
        let mut mac = Mac256::new_from_slice(&self.key)
            .map_err(|_| SolarError::crypto("solar.error.services.link_key"))?;
        mac.update(CONTEXT);
        mac.update(payload);
        Ok(mac)
    }

    pub fn verify(&mut self, token: &str, now_ms: u64) -> SolarResult<Claims> {
        let mut parts = token.split('.');
        let (Some("v1"), Some(payload_hex), Some(mac_hex), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(denied());
        };
        let payload = unhex(payload_hex).ok_or_else(denied)?;
        let sent = unhex(mac_hex).ok_or_else(denied)?;
        self.mac(&payload)?
            .verify_slice(&sent)
            .map_err(|_| denied())?;
        let claims: Claims = serde_json::from_slice(&payload).map_err(|_| denied())?;
        let valid_name = !claims.name.is_empty()
            && claims.name.chars().count() <= MAX_NAME
            && !claims.name.chars().any(char::is_control);
        let valid_nonce = claims.n.len() >= 16
            && claims.n.len() <= 64
            && claims.n.bytes().all(|b| b.is_ascii_hexdigit());
        let fresh = claims.exp > now_ms && claims.exp <= now_ms.saturating_add(MAX_LIFETIME_MS);
        if claims.aud != AUDIENCE
            || !valid_uid(&claims.uid)
            || !valid_name
            || !valid_nonce
            || !fresh
        {
            return Err(denied());
        }
        self.seen.retain(|_, exp| *exp > now_ms);
        if self.seen.len() >= MAX_SEEN || self.seen.contains_key(&claims.n) {
            return Err(denied());
        }
        self.seen.insert(claims.n.clone(), claims.exp);
        Ok(claims)
    }

    #[must_use]
    pub fn sign(
        &self,
        kind: Kind,
        uid: &str,
        name: &str,
        nonce: &str,
        exp_ms: u64,
    ) -> Option<String> {
        let payload = serde_json::json!({
            "aud": AUDIENCE, "exp": exp_ms, "n": nonce, "k": kind.label(), "uid": uid, "name": name
        })
        .to_string()
        .into_bytes();
        let tag = self.mac(&payload).ok()?.finalize().into_bytes();
        Some(format!("v1.{}.{}", hex(&payload), hex(tag.as_slice())))
    }
}
