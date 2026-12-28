use serde::{Deserialize, Serialize};
use solar_domain::{ProjectId, SolarError, SolarResult};

pub const GENESIS: [u8; 32] = [0u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Allowed,
    Denied,
    Asked,
    Executed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditEntry {
    pub seq: u64,
    pub at_ms: u64,
    pub project: ProjectId,
    pub actor: String,
    pub event: String,
    pub capability: String,
    pub outcome: Outcome,
    pub prev: [u8; 32],
}

impl AuditEntry {
    pub fn hash(&self) -> SolarResult<[u8; 32]> {
        let bytes = serde_json::to_vec(self).map_err(|e| {
            SolarError::invalid("solar.error.audit.encode").with_detail(e.to_string())
        })?;
        Ok(*blake3::hash(&bytes).as_bytes())
    }
}

#[derive(Debug)]
pub struct AuditChain {
    seq: u64,
    prev: [u8; 32],
}

impl Default for AuditChain {
    fn default() -> Self {
        Self {
            seq: 0,
            prev: GENESIS,
        }
    }
}

impl AuditChain {
    #[must_use]
    pub const fn resume(seq: u64, prev: [u8; 32]) -> Self {
        Self { seq, prev }
    }

    pub fn next(
        &mut self,
        at_ms: u64,
        project: ProjectId,
        actor: &str,
        event: &str,
        capability: &str,
        outcome: Outcome,
    ) -> SolarResult<AuditEntry> {
        let entry = AuditEntry {
            seq: self.seq,
            at_ms,
            project,
            actor: actor.to_owned(),
            event: event.to_owned(),
            capability: capability.to_owned(),
            outcome,
            prev: self.prev,
        };
        self.prev = entry.hash()?;
        self.seq = self
            .seq
            .checked_add(1)
            .ok_or(SolarError::limit("solar.error.audit.full"))?;
        Ok(entry)
    }
}

pub fn verify_entries(entries: &[AuditEntry]) -> SolarResult<[u8; 32]> {
    let mut prev = GENESIS;
    for (index, entry) in entries.iter().enumerate() {
        let expected =
            u64::try_from(index).map_err(|_| SolarError::limit("solar.error.audit.full"))?;
        if entry.seq != expected || entry.prev != prev {
            return Err(SolarError::integrity("solar.error.audit.broken"));
        }
        prev = entry.hash()?;
    }
    Ok(prev)
}
