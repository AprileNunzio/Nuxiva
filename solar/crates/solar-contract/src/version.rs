use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ContractVersion {
    major: u16,
    minor: u16,
}

impl ContractVersion {
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    #[must_use]
    pub const fn major(self) -> u16 {
        self.major
    }

    #[must_use]
    pub const fn minor(self) -> u16 {
        self.minor
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractWindow {
    min: ContractVersion,
    max: ContractVersion,
}

impl ContractWindow {
    pub fn new(min: ContractVersion, max: ContractVersion) -> SolarResult<Self> {
        if min > max {
            return Err(SolarError::invalid("solar.error.contract.window"));
        }
        Ok(Self { min, max })
    }

    #[must_use]
    pub fn contains(self, version: ContractVersion) -> bool {
        version >= self.min && version <= self.max
    }

    pub fn require(self, version: ContractVersion) -> SolarResult<()> {
        if self.contains(version) {
            Ok(())
        } else {
            Err(SolarError::denied("solar.error.contract.out_of_window"))
        }
    }
}
