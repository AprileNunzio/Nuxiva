use solar_domain::{SolarError, SolarResult};

const MAX_ENTRIES: usize = 100_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub at_ms: u64,
    pub action: String,
    pub prev: [u8; 32],
    pub hash: [u8; 32],
}

#[derive(Debug, Clone, Default)]
pub struct AuditLog {
    entries: Vec<AuditEntry>,
}

fn digest(prev: &[u8; 32], at_ms: u64, action: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(prev);
    hasher.update(&at_ms.to_le_bytes());
    hasher.update(action.as_bytes());
    *hasher.finalize().as_bytes()
}

impl AuditLog {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append(&mut self, at_ms: u64, action: &str) -> SolarResult<()> {
        if self.entries.len() >= MAX_ENTRIES {
            return Err(SolarError::limit("solar.error.audit.full"));
        }
        let prev = self.entries.last().map_or([0; 32], |e| e.hash);
        let hash = digest(&prev, at_ms, action);
        self.entries.push(AuditEntry {
            at_ms,
            action: action.to_owned(),
            prev,
            hash,
        });
        Ok(())
    }

    #[must_use]
    pub fn entries(&self) -> &[AuditEntry] {
        &self.entries
    }

    pub fn verify(&self) -> SolarResult<()> {
        let mut prev = [0u8; 32];
        for entry in &self.entries {
            if entry.prev != prev || entry.hash != digest(&prev, entry.at_ms, &entry.action) {
                return Err(SolarError::integrity("solar.error.audit.broken"));
            }
            prev = entry.hash;
        }
        Ok(())
    }

    pub fn restore(entries: Vec<AuditEntry>) -> SolarResult<Self> {
        if entries.len() > MAX_ENTRIES {
            return Err(SolarError::limit("solar.error.audit.full"));
        }
        let log = Self { entries };
        log.verify()?;
        Ok(log)
    }

    pub fn tamper_for_test(&mut self, index: usize, action: &str) {
        if let Some(entry) = self.entries.get_mut(index) {
            action.clone_into(&mut entry.action);
        }
    }
}
