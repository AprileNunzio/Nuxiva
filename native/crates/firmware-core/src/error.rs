#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareError {
    UnknownModule,
    DuplicateModule,
    RamBudget,
    FlashBudget,
    UnsignedImage,
    Downgrade,
    NoPendingUpdate,
    Actuator,
}

impl FirmwareError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::UnknownModule => "firmware.error.unknown_module",
            Self::DuplicateModule => "firmware.error.duplicate_module",
            Self::RamBudget => "firmware.error.ram_budget",
            Self::FlashBudget => "firmware.error.flash_budget",
            Self::UnsignedImage => "firmware.error.unsigned_image",
            Self::Downgrade => "firmware.error.downgrade",
            Self::NoPendingUpdate => "firmware.error.no_pending_update",
            Self::Actuator => "firmware.error.actuator",
        }
    }
}

pub type FirmwareResult<T> = Result<T, FirmwareError>;
