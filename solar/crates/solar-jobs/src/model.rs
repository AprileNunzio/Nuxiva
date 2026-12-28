use serde::{Deserialize, Serialize};
use solar_domain::{JobId, Label, ProjectId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    Interactive,
    Normal,
    Night,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    WaitingConsent,
    Running,
    Paused,
    Succeeded,
    Failed,
    Cancelled,
    Expired,
}

impl JobState {
    #[must_use]
    pub const fn terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Cancelled | Self::Expired
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Restart,
    User,
    Resources,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Payload {
    Script {
        interpreter: String,
        file: String,
        args: Vec<String>,
    },
    Plan {
        plan: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobSpec {
    pub project: ProjectId,
    pub title: Label,
    pub class: Class,
    pub payload: Payload,
    pub deadline_ms: Option<u64>,
    pub has_effects: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Submitted { job: JobId, spec: JobSpec },
    Started { job: JobId },
    NeedsConsent { job: JobId },
    ConsentGiven { job: JobId },
    Paused { job: JobId, reason: Reason },
    Resumed { job: JobId },
    Succeeded { job: JobId, summary: String },
    Failed { job: JobId, key: String },
    Cancelled { job: JobId },
    Expired { job: JobId },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobRecord {
    pub id: JobId,
    pub spec: JobSpec,
    pub state: JobState,
    pub reason: Option<Reason>,
    pub summary: Option<String>,
    pub error_key: Option<String>,
    pub submitted_ms: u64,
}
