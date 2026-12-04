use serde::{Deserialize, Serialize};

use crate::error::{IncidentError, IncidentResult};
use crate::shape::{fingerprint, mask};

pub const MAX_GROUPS: usize = 512;
pub const STORM: u32 = 20;
pub const MAX_RETRIES: u8 = 1;
pub const MAX_STATE_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Retry,
    Person,
    Quiet,
}

impl Action {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Retry => "retry",
            Self::Person => "person",
            Self::Quiet => "quiet",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub fingerprint: String,
    pub source: String,
    pub shape: String,
    pub count: u32,
    pub first_day: u32,
    pub last_day: u32,
    pub retries: u8,
    pub recovered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Observation {
    pub fingerprint: String,
    pub count: u32,
    pub fresh: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Desk {
    groups: Vec<Group>,
}

fn source_ok(source: &str) -> bool {
    !source.is_empty()
        && source.len() <= 64
        && source.bytes().all(|b| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || matches!(b, b'_' | b'.' | b':' | b'/' | b'-')
        })
}

impl Desk {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, source: &str, text: &str, day: u32) -> IncidentResult<Observation> {
        if !source_ok(source) {
            return Err(IncidentError::Invalid("source"));
        }
        let print = fingerprint(source, text);
        if let Some(group) = self.groups.iter_mut().find(|g| g.fingerprint == print) {
            group.count = group.count.saturating_add(1);
            group.last_day = group.last_day.max(day);
            group.recovered = false;
            return Ok(Observation {
                fingerprint: print,
                count: group.count,
                fresh: false,
            });
        }
        if self.groups.len() >= MAX_GROUPS {
            return Err(IncidentError::Full);
        }
        self.groups.push(Group {
            fingerprint: print.clone(),
            source: source.to_owned(),
            shape: mask(text),
            count: 1,
            first_day: day,
            last_day: day,
            retries: 0,
            recovered: false,
        });
        Ok(Observation {
            fingerprint: print,
            count: 1,
            fresh: true,
        })
    }

    fn find(&mut self, print: &str) -> IncidentResult<&mut Group> {
        self.groups
            .iter_mut()
            .find(|g| g.fingerprint == print)
            .ok_or(IncidentError::Unknown)
    }

    pub fn recovered(&mut self, print: &str) -> IncidentResult<()> {
        self.find(print)?.recovered = true;
        Ok(())
    }

    pub fn decide(&mut self, print: &str, retryable: bool) -> IncidentResult<Action> {
        let group = self.find(print)?;
        if group.recovered {
            return Ok(Action::Quiet);
        }
        if !retryable || group.count >= STORM || group.retries >= MAX_RETRIES {
            return Ok(Action::Person);
        }
        group.retries = group.retries.saturating_add(1);
        Ok(Action::Retry)
    }

    #[must_use]
    pub fn open(&self) -> Vec<&Group> {
        let mut open: Vec<&Group> = self.groups.iter().filter(|g| !g.recovered).collect();
        open.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| a.fingerprint.cmp(&b.fingerprint))
        });
        open
    }

    pub fn to_json(&self) -> IncidentResult<String> {
        let text = serde_json::to_string(self)?;
        if text.len() > MAX_STATE_BYTES {
            return Err(IncidentError::Full);
        }
        Ok(text)
    }

    pub fn from_json(text: &str) -> IncidentResult<Self> {
        if text.len() > MAX_STATE_BYTES {
            return Err(IncidentError::Full);
        }
        let desk: Self = serde_json::from_str(text)?;
        if desk.groups.len() > MAX_GROUPS
            || desk.groups.iter().any(|g| {
                !source_ok(&g.source)
                    || g.retries > MAX_RETRIES
                    || g.shape.len() > 4 * crate::shape::MAX_SHAPE
            })
        {
            return Err(IncidentError::Invalid("state"));
        }
        Ok(desk)
    }
}
