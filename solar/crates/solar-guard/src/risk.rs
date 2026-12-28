use serde::{Deserialize, Serialize};
use solar_domain::ExecMode;

use crate::capability::Capability;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Contained,
    Personal,
    Files,
    Critical,
}

impl Risk {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Contained => "solar.risk.contained",
            Self::Personal => "solar.risk.personal",
            Self::Files => "solar.risk.files",
            Self::Critical => "solar.risk.critical",
        }
    }
}

#[must_use]
pub fn effective_risk(capability: &Capability, mode: ExecMode) -> Risk {
    let base = capability.base_risk();
    match (capability, mode) {
        (Capability::RunScript { .. }, ExecMode::Direct) => base.max(Risk::Files),
        _ => base,
    }
}
