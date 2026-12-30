use ed25519_dalek::SigningKey;
use solar_domain::SolarResult;

use crate::replica::Snapshot;
use crate::state::CoordinatorState;

#[derive(Debug)]
pub struct Primary {
    key: SigningKey,
    epoch: u64,
    sequence: u64,
}

impl Primary {
    #[must_use]
    pub const fn new(key: SigningKey, epoch: u64) -> Self {
        Self {
            key,
            epoch,
            sequence: 0,
        }
    }

    pub fn publish(&mut self, state: &CoordinatorState) -> SolarResult<Snapshot> {
        let next = self.sequence.saturating_add(1);
        let snapshot = Snapshot::create(&self.key, self.epoch, next, state.encode()?)?;
        self.sequence = next;
        Ok(snapshot)
    }

    #[must_use]
    pub const fn sequence(&self) -> u64 {
        self.sequence
    }
}
