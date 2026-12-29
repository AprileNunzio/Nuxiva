use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    ReadProject,
    WriteProject,
    Network,
    Exec,
    Secrets,
    Finance,
    Destroy,
}

impl Capability {
    const fn bit(self) -> u16 {
        match self {
            Self::ReadProject => 1,
            Self::WriteProject => 2,
            Self::Network => 4,
            Self::Exec => 8,
            Self::Secrets => 16,
            Self::Finance => 32,
            Self::Destroy => 64,
        }
    }

    #[must_use]
    pub const fn critical(self) -> bool {
        matches!(
            self,
            Self::Exec | Self::Secrets | Self::Finance | Self::Destroy
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CapabilitySet(u16);

impl CapabilitySet {
    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    #[must_use]
    pub const fn with(self, capability: Capability) -> Self {
        Self(self.0 | capability.bit())
    }

    #[must_use]
    pub const fn contains(self, capability: Capability) -> bool {
        self.0 & capability.bit() != 0
    }

    #[must_use]
    pub const fn is_subset_of(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }
}

impl FromIterator<Capability> for CapabilitySet {
    fn from_iter<T: IntoIterator<Item = Capability>>(iter: T) -> Self {
        iter.into_iter().fold(Self::empty(), Self::with)
    }
}
