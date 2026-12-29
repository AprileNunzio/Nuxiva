use serde::{Deserialize, Serialize};

use crate::hex;

const DOMAIN: &[u8] = b"nuxiva.solar.audit.v1\n";
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub seq: u64,
    pub ts_ms: u64,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub prev: String,
    pub hash: String,
    pub sig: String,
}

impl Entry {
    #[must_use]
    pub fn digest(
        seq: u64,
        ts_ms: u64,
        actor: &str,
        action: &str,
        target: &str,
        prev: &str,
    ) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(DOMAIN);
        hasher.update(&seq.to_be_bytes());
        hasher.update(&ts_ms.to_be_bytes());
        for field in [actor, action, target, prev] {
            hasher.update(&u64::try_from(field.len()).unwrap_or(u64::MAX).to_be_bytes());
            hasher.update(field.as_bytes());
        }
        hex::encode(hasher.finalize().as_bytes())
    }

    #[must_use]
    pub fn recomputed(&self) -> String {
        Self::digest(
            self.seq,
            self.ts_ms,
            &self.actor,
            &self.action,
            &self.target,
            &self.prev,
        )
    }
}
