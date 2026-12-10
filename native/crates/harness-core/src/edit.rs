use serde::{Deserialize, Serialize};

use crate::component::{Component, Policy};
use crate::error::{HarnessError, HarnessResult};
use crate::harness::Harness;
use crate::screen::screen_text;

pub const MAX_EDITS_PER_CANDIDATE: usize = 16;
pub const MAX_RATIONALE: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    General,
    Domain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    Set { content: String },
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub component: Component,
    pub name: String,
    pub op: Op,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub scope: Scope,
    pub edits: Vec<Edit>,
}

impl Edit {
    pub fn validate(&self) -> HarnessResult<()> {
        if self.rationale.len() > MAX_RATIONALE {
            return Err(HarnessError::TooLarge("rationale"));
        }
        screen_text(&self.rationale)
    }

    pub fn apply(&self, harness: &mut Harness) -> HarnessResult<()> {
        self.validate()?;
        match &self.op {
            Op::Set { content } => harness.set(self.component, &self.name, content),
            Op::Remove => harness.remove(self.component, &self.name),
        }
    }
}

impl Candidate {
    #[must_use]
    pub fn touches_locked(&self, policy: &Policy) -> Option<Component> {
        self.edits
            .iter()
            .map(|e| e.component)
            .find(|c| policy.is_locked(*c))
    }

    pub fn validate(&self) -> HarnessResult<()> {
        if self.edits.is_empty() {
            return Err(HarnessError::EmptyContent);
        }
        if self.edits.len() > MAX_EDITS_PER_CANDIDATE {
            return Err(HarnessError::TooMany("edits in candidate"));
        }
        self.edits.iter().try_for_each(Edit::validate)
    }

    pub fn apply(&self, base: &Harness, policy: &Policy) -> HarnessResult<Harness> {
        self.validate()?;
        if let Some(component) = self.touches_locked(policy) {
            return Err(HarnessError::Locked(component));
        }
        let mut next = base.clone();
        for edit in &self.edits {
            edit.apply(&mut next)?;
        }
        Ok(next)
    }

    #[must_use]
    pub fn rationale(&self) -> String {
        let mut seen: Vec<&str> = Vec::new();
        for edit in &self.edits {
            let text = edit.rationale.trim();
            if !text.is_empty() && !seen.contains(&text) {
                seen.push(text);
            }
        }
        seen.join(" ")
    }
}
