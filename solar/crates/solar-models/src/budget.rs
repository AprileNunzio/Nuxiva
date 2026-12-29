use solar_domain::{SolarError, SolarResult};

pub type Cost = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    limit: Cost,
    spent: Cost,
}

impl Budget {
    #[must_use]
    pub const fn new(limit: Cost) -> Self {
        Self { limit, spent: 0 }
    }

    #[must_use]
    pub const fn remaining(self) -> Cost {
        self.limit.saturating_sub(self.spent)
    }

    pub const fn check(self, estimate: Cost) -> SolarResult<()> {
        if estimate > self.remaining() {
            Err(SolarError::limit("solar.error.models.budget"))
        } else {
            Ok(())
        }
    }

    pub fn charge(&mut self, cost: Cost) -> SolarResult<()> {
        self.check(cost)?;
        self.spent = self.spent.saturating_add(cost);
        Ok(())
    }
}
