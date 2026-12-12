use serde::{Deserialize, Serialize};

use nuxiva_cam_event::Kind;

use crate::action::Action;
use crate::context::{ArmMode, Occupancy};
use crate::error::RuleError;

pub const MAX_ACTIONS: usize = 8;
pub const MAX_LIST: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub from_min: u16,
    pub to_min: u16,
}

impl Window {
    #[must_use]
    pub const fn contains(self, minute: u16) -> bool {
        if self.from_min <= self.to_min {
            minute >= self.from_min && minute < self.to_min
        } else {
            minute >= self.from_min || minute < self.to_min
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub kinds: Vec<Kind>,
    pub cameras: Vec<String>,
    pub rooms: Vec<String>,
    pub zones: Vec<String>,
    pub labels: Vec<String>,
    pub min_confidence: f32,
    pub modes: Vec<ArmMode>,
    pub occupancy: Occupancy,
    pub window: Option<Window>,
    pub cooldown_s: u32,
    pub actions: Vec<Action>,
}

fn id_ok(raw: &str) -> bool {
    (1..=40).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

impl Rule {
    pub fn validate(&self) -> Result<(), RuleError> {
        if !id_ok(&self.id) {
            return Err(RuleError::Id);
        }
        if !(1..=80).contains(&self.name.chars().count()) || self.name.chars().any(char::is_control)
        {
            return Err(RuleError::Name);
        }
        let lists = [
            self.kinds.len(),
            self.cameras.len(),
            self.rooms.len(),
            self.zones.len(),
            self.labels.len(),
            self.modes.len(),
        ];
        if lists.into_iter().any(|n| n > MAX_LIST)
            || self.actions.is_empty()
            || self.actions.len() > MAX_ACTIONS
        {
            return Err(RuleError::Limits);
        }
        if !self.min_confidence.is_finite() || !(0.0..=1.0).contains(&self.min_confidence) {
            return Err(RuleError::Confidence);
        }
        if self
            .window
            .is_some_and(|w| w.from_min > 1439 || w.to_min > 1439)
        {
            return Err(RuleError::Window);
        }
        if !self
            .cameras
            .iter()
            .chain(&self.rooms)
            .chain(&self.zones)
            .all(|s| id_ok(s))
        {
            return Err(RuleError::Id);
        }
        self.actions.iter().try_for_each(Action::validate)
    }
}
