use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quota {
    limit: u64,
    used: u64,
}

impl Quota {
    #[must_use]
    pub const fn new(limit: u64) -> Self {
        Self { limit, used: 0 }
    }

    pub fn reserve(&mut self, bytes: u64) -> SolarResult<()> {
        let next = self
            .used
            .checked_add(bytes)
            .ok_or(SolarError::limit("solar.error.vfs.quota"))?;
        if next > self.limit {
            return Err(SolarError::limit("solar.error.vfs.quota"));
        }
        self.used = next;
        Ok(())
    }

    pub const fn release(&mut self, bytes: u64) {
        self.used = self.used.saturating_sub(bytes);
    }

    #[must_use]
    pub const fn used(&self) -> u64 {
        self.used
    }

    #[must_use]
    pub const fn free(&self) -> u64 {
        self.limit.saturating_sub(self.used)
    }

    #[must_use]
    pub const fn warning(&self) -> bool {
        self.limit > 0 && self.used >= self.limit.saturating_sub(self.limit / 10)
    }
}
