use serde::{Deserialize, Serialize};

use crate::error::RuleError;

pub const MAX_TEXT: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Notify { text: String },
    Agent { agent: String, prompt: String },
    Automation { event: String },
    Record { seconds: u32 },
    Ptz { preset: String },
}

fn token(raw: &str) -> bool {
    (1..=40).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn text(raw: &str) -> bool {
    (1..=MAX_TEXT).contains(&raw.chars().count())
        && !raw.chars().any(|c| c.is_control() && c != '\n')
}

impl Action {
    pub fn validate(&self) -> Result<(), RuleError> {
        let ok = match self {
            Self::Notify { text: t } => text(t),
            Self::Agent { agent, prompt } => token(agent) && text(prompt),
            Self::Automation { event } => token(event),
            Self::Record { seconds } => (5..=3600).contains(seconds),
            Self::Ptz { preset } => {
                (1..=40).contains(&preset.len()) && !preset.chars().any(char::is_control)
            }
        };
        if ok { Ok(()) } else { Err(RuleError::Action) }
    }
}
