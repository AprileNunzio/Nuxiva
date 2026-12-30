use crate::error::{FirmwareError, FirmwareResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    A,
    B,
}

impl Slot {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending {
    pub slot: Slot,
    pub version: u32,
    pub deadline: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Idle,
    Waiting,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ota {
    active: Slot,
    version: u32,
    pending: Option<Pending>,
    health_window: u64,
}

impl Ota {
    #[must_use]
    pub const fn new(active: Slot, version: u32, health_window: u64) -> Self {
        Self {
            active,
            version,
            pending: None,
            health_window,
        }
    }

    #[must_use]
    pub const fn active(&self) -> Slot {
        self.active
    }

    #[must_use]
    pub const fn version(&self) -> u32 {
        self.version
    }

    pub fn begin(&mut self, version: u32, signature_valid: bool, now: u64) -> FirmwareResult<Slot> {
        if !signature_valid {
            return Err(FirmwareError::UnsignedImage);
        }
        if version <= self.version {
            return Err(FirmwareError::Downgrade);
        }
        let slot = self.active.other();
        self.pending = Some(Pending {
            slot,
            version,
            deadline: now.saturating_add(self.health_window),
        });
        Ok(slot)
    }

    pub fn boot_pending(&mut self) -> FirmwareResult<Slot> {
        let pending = self.pending.ok_or(FirmwareError::NoPendingUpdate)?;
        self.active = pending.slot;
        Ok(self.active)
    }

    pub fn confirm(&mut self) -> FirmwareResult<()> {
        let pending = self.pending.take().ok_or(FirmwareError::NoPendingUpdate)?;
        self.version = pending.version;
        Ok(())
    }

    pub fn tick(&mut self, now: u64) -> Outcome {
        match self.pending {
            None => Outcome::Idle,
            Some(pending) if now >= pending.deadline => {
                self.pending = None;
                self.active = pending.slot.other();
                Outcome::RolledBack
            }
            Some(_) => Outcome::Waiting,
        }
    }
}
