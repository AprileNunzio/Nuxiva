use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

pub const MAX_SERVICES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartKind {
    Auto,
    Manual,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceDef {
    pub id: String,
    pub start: StartKind,
    pub depends_on: Vec<String>,
    pub critical: bool,
}

#[derive(Debug)]
pub struct Graph {
    defs: BTreeMap<String, ServiceDef>,
}

fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
}

impl Graph {
    pub fn new(list: Vec<ServiceDef>) -> SolarResult<Self> {
        if list.len() > MAX_SERVICES {
            return Err(SolarError::limit("solar.error.procs.full"));
        }
        let mut defs = BTreeMap::new();
        for def in list {
            if !id_ok(&def.id) || def.depends_on.iter().any(|d| !id_ok(d) || *d == def.id) {
                return Err(SolarError::invalid("solar.error.procs.id"));
            }
            if defs.insert(def.id.clone(), def).is_some() {
                return Err(SolarError::invalid("solar.error.procs.duplicate"));
            }
        }
        for def in defs.values() {
            if def.depends_on.iter().any(|d| !defs.contains_key(d)) {
                return Err(SolarError::not_found("solar.error.procs.dependency"));
            }
        }
        let graph = Self { defs };
        graph.order(|_| true)?;
        Ok(graph)
    }

    fn order(&self, keep: impl Fn(&ServiceDef) -> bool) -> SolarResult<Vec<String>> {
        let wanted: BTreeSet<&str> = self
            .defs
            .values()
            .filter(|d| keep(d))
            .map(|d| d.id.as_str())
            .collect();
        let mut done: Vec<String> = Vec::new();
        let mut placed: BTreeSet<String> = BTreeSet::new();
        while done.len() < wanted.len() {
            let before = done.len();
            for id in &wanted {
                let Some(def) = self.defs.get(*id) else {
                    continue;
                };
                let ready = !placed.contains(*id)
                    && def
                        .depends_on
                        .iter()
                        .all(|d| placed.contains(d) || !wanted.contains(d.as_str()));
                if ready {
                    placed.insert((*id).to_owned());
                    done.push((*id).to_owned());
                }
            }
            if done.len() == before {
                return Err(SolarError::invalid("solar.error.procs.cycle"));
            }
        }
        Ok(done)
    }

    pub fn start_order(&self) -> SolarResult<Vec<String>> {
        let mut closure = BTreeSet::new();
        let mut stack: Vec<&str> = self
            .defs
            .values()
            .filter(|d| d.start == StartKind::Auto)
            .map(|d| d.id.as_str())
            .collect();
        while let Some(id) = stack.pop() {
            if closure.insert(id.to_owned()) {
                if let Some(def) = self.defs.get(id) {
                    stack.extend(def.depends_on.iter().map(String::as_str));
                }
            }
        }
        if closure.iter().any(|id| {
            self.defs
                .get(id)
                .is_some_and(|d| d.start == StartKind::Disabled)
        }) {
            return Err(SolarError::denied("solar.error.procs.disabled_dependency"));
        }
        self.order(|d| closure.contains(&d.id))
    }

    #[must_use]
    pub fn dependents(&self, id: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut frontier = vec![id.to_owned()];
        while let Some(current) = frontier.pop() {
            for def in self.defs.values() {
                if def.depends_on.contains(&current) && found.insert(def.id.clone()) {
                    frontier.push(def.id.clone());
                }
            }
        }
        found
    }

    pub fn can_stop(&self, id: &str, running: &BTreeSet<String>) -> SolarResult<()> {
        let def = self
            .defs
            .get(id)
            .ok_or(SolarError::not_found("solar.error.procs.unknown"))?;
        if def.critical {
            return Err(SolarError::denied("solar.error.procs.critical"));
        }
        if self.dependents(id).iter().any(|d| running.contains(d)) {
            return Err(SolarError::new(
                solar_domain::ErrorKind::Conflict,
                "solar.error.procs.in_use",
            ));
        }
        Ok(())
    }
}
