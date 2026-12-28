use serde::{Deserialize, Serialize};

use crate::error::{SolarError, SolarResult};
use crate::id::ProjectId;
use crate::label::Label;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecMode {
    #[default]
    Sandbox,
    Direct,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: ProjectId,
    pub name: Label,
    pub dir: String,
    pub created_ms: u64,
    pub mode: ExecMode,
}

impl Project {
    #[must_use]
    pub fn new(id: ProjectId, name: Label, created_ms: u64) -> Self {
        let dir = format!("{}-{}", name.slug(), id.short());
        Self {
            id,
            name,
            dir,
            created_ms,
            mode: ExecMode::Sandbox,
        }
    }

    pub fn validate(&self) -> SolarResult<()> {
        let expected = format!("{}-{}", self.name.slug(), self.id.short());
        if self.dir == expected {
            Ok(())
        } else {
            Err(SolarError::integrity("solar.error.project.dir_mismatch"))
        }
    }
}
