use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

use crate::def::{Scope, SettingDef};
use crate::value::Value;

pub const MAX_HISTORY: usize = 1000;
pub const MAX_DEFS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: String,
    pub owner: Option<String>,
    pub actor: String,
    pub previous: Value,
    pub next: Value,
    pub at_ms: u64,
}

#[derive(Debug, Default)]
pub struct Settings {
    defs: BTreeMap<String, SettingDef>,
    values: BTreeMap<(String, Option<String>), Value>,
    history: Vec<Change>,
}

impl Settings {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, def: SettingDef) -> SolarResult<()> {
        def.validate()?;
        if self.defs.len() >= MAX_DEFS {
            return Err(SolarError::limit("solar.error.settings.full"));
        }
        if self.defs.contains_key(&def.id) {
            return Err(SolarError::new(
                solar_domain::ErrorKind::Conflict,
                "solar.error.settings.duplicate",
            ));
        }
        self.defs.insert(def.id.clone(), def);
        Ok(())
    }

    fn def(&self, id: &str) -> SolarResult<&SettingDef> {
        self.defs
            .get(id)
            .ok_or(SolarError::not_found("solar.error.settings.unknown"))
    }

    fn slot(def: &SettingDef, owner: Option<&str>) -> SolarResult<Option<String>> {
        match (def.scope, owner) {
            (Scope::Machine, None) => Ok(None),
            (Scope::User, Some(o)) if !o.is_empty() => Ok(Some(o.to_owned())),
            _ => Err(SolarError::invalid("solar.error.settings.scope")),
        }
    }

    pub fn get(&self, id: &str, owner: Option<&str>) -> SolarResult<Value> {
        let def = self.def(id)?;
        let slot = Self::slot(def, owner)?;
        Ok(self
            .values
            .get(&(id.to_owned(), slot))
            .unwrap_or(&def.default)
            .clone())
    }

    pub fn set(
        &mut self,
        id: &str,
        owner: Option<&str>,
        value: Value,
        actor: &str,
        capabilities: &[String],
        now_ms: u64,
    ) -> SolarResult<Change> {
        let def = self.def(id)?;
        let slot = Self::slot(def, owner)?;
        if let Some(needed) = &def.capability {
            if !capabilities.iter().any(|c| c == needed || c == "*") {
                return Err(SolarError::denied("solar.error.settings.denied"));
            }
        }
        def.check(&value)?;
        let previous = self.get(id, owner)?;
        let change = Change {
            id: id.to_owned(),
            owner: slot.clone(),
            actor: actor.to_owned(),
            previous,
            next: value.clone(),
            at_ms: now_ms,
        };
        self.values.insert((id.to_owned(), slot), value);
        if self.history.len() >= MAX_HISTORY {
            self.history.remove(0);
        }
        self.history.push(change.clone());
        Ok(change)
    }

    pub fn reset(
        &mut self,
        id: &str,
        owner: Option<&str>,
        actor: &str,
        capabilities: &[String],
        now_ms: u64,
    ) -> SolarResult<Change> {
        let default = self.def(id)?.default.clone();
        self.set(id, owner, default, actor, capabilities, now_ms)
    }

    pub fn undo(
        &mut self,
        actor: &str,
        capabilities: &[String],
        now_ms: u64,
    ) -> SolarResult<Change> {
        let last = self
            .history
            .last()
            .cloned()
            .ok_or(SolarError::not_found("solar.error.settings.history"))?;
        self.history.pop();
        let owner = last.owner.clone();
        self.set(
            &last.id,
            owner.as_deref(),
            last.previous,
            actor,
            capabilities,
            now_ms,
        )
    }

    #[must_use]
    pub fn history(&self) -> &[Change] {
        &self.history
    }

    #[must_use]
    pub fn search(&self, needle: &str) -> Vec<&SettingDef> {
        let lower = needle.to_ascii_lowercase();
        self.defs
            .values()
            .filter(|d| d.id.contains(&lower))
            .collect()
    }
}
