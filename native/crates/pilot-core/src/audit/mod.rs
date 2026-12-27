use core::fmt::Write;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::PilotResult;
use crate::sanitizer::{sanitize_input, scrub_pii};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEntry {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub actor: String,
    pub action: String,
    pub prev_hash: String,
    pub entry_hash: String,
}

#[derive(Debug, Default, Clone)]
pub struct AuditLedger {
    entries: Vec<AuditEntry>,
}

impl AuditLedger {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn append(
        &mut self,
        actor: &str,
        action: &str,
        timestamp_ms: u64,
    ) -> PilotResult<AuditEntry> {
        let clean_actor = scrub_pii(&sanitize_input(actor)?).sanitized_text;
        let clean_action = scrub_pii(&sanitize_input(action)?).sanitized_text;
        let seq = u64::try_from(self.entries.len()).unwrap_or(u64::MAX);
        let prev = self.entries.last().map_or_else(
            || String::from("0000000000000000"),
            |e| e.entry_hash.clone(),
        );
        let hash = compute_entry_hash(seq, timestamp_ms, &clean_actor, &clean_action, &prev);

        let entry = AuditEntry {
            sequence: seq,
            timestamp_ms,
            actor: clean_actor,
            action: clean_action,
            prev_hash: prev,
            entry_hash: hash,
        };
        self.entries.push(entry.clone());
        Ok(entry)
    }

    #[must_use]
    pub fn entries(&self) -> &[AuditEntry] {
        &self.entries
    }

    #[must_use]
    pub fn verify_chain(&self) -> bool {
        let mut expected_prev = String::from("0000000000000000");
        for (idx, entry) in self.entries.iter().enumerate() {
            let expected_seq = u64::try_from(idx).unwrap_or(u64::MAX);
            if entry.sequence != expected_seq || entry.prev_hash != expected_prev {
                return false;
            }
            let recomputed = compute_entry_hash(
                entry.sequence,
                entry.timestamp_ms,
                &entry.actor,
                &entry.action,
                &entry.prev_hash,
            );
            if entry.entry_hash != recomputed {
                return false;
            }
            expected_prev.clone_from(&entry.entry_hash);
        }
        true
    }
}

fn compute_entry_hash(
    sequence: u64,
    timestamp_ms: u64,
    actor: &str,
    action: &str,
    prev_hash: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"nuxiva-audit-v1:");
    hasher.update(sequence.to_be_bytes());
    hasher.update(timestamp_ms.to_be_bytes());
    hasher.update(actor.as_bytes());
    hasher.update(b":");
    hasher.update(action.as_bytes());
    hasher.update(b":");
    hasher.update(prev_hash.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        let _ = write!(out, "{byte:02x}");
    }
    out
}
