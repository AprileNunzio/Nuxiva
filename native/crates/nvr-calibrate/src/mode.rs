use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Balanced,
    Saver,
    Accuracy,
}

impl Mode {
    #[must_use]
    pub const fn budget_percent(self) -> u64 {
        match self {
            Self::Saver => 35,
            Self::Balanced => 65,
            Self::Accuracy => 90,
        }
    }

    #[must_use]
    pub const fn max_fps(self) -> u8 {
        match self {
            Self::Saver => 3,
            Self::Balanced => 5,
            Self::Accuracy => 8,
        }
    }
}
