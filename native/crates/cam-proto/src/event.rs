use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Guard,
    Fingerprint,
    Onvif,
    Profiles,
    PathProbe,
    SubStream,
    Verify,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageEvent {
    pub stage: Stage,
    pub percent: u8,
}

impl StageEvent {
    #[must_use]
    pub const fn new(stage: Stage, percent: u8) -> Self {
        Self { stage, percent }
    }
}
