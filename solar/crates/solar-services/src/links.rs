use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use solar_domain::{SolarError, SolarResult};

const FILE: &str = "links.json";
const MAX_LINKS: usize = 512;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub name: String,
    pub active: bool,
}

#[derive(Debug)]
pub struct LinkStore {
    path: PathBuf,
    entries: BTreeMap<String, Link>,
}

impl LinkStore {
    pub fn open(dir: &std::path::Path) -> SolarResult<Self> {
        let path = dir.join(FILE);
        let entries = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| SolarError::integrity("solar.error.services.links"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(e) => return Err(SolarError::io("solar.error.services.links_read", &e)),
        };
        Ok(Self { path, entries })
    }

    #[must_use]
    pub fn is_active(&self, uid: &str) -> bool {
        self.entries.get(uid).is_some_and(|l| l.active)
    }

    #[must_use]
    pub fn active_count(&self) -> usize {
        self.entries.values().filter(|l| l.active).count()
    }

    pub fn grant(&mut self, uid: &str, name: &str) -> SolarResult<()> {
        if self.entries.len() >= MAX_LINKS && !self.entries.contains_key(uid) {
            return Err(SolarError::limit("solar.error.services.links_full"));
        }
        self.entries.insert(
            uid.to_owned(),
            Link {
                name: name.to_owned(),
                active: true,
            },
        );
        self.save()
    }

    pub fn revoke(&mut self, uid: &str) -> SolarResult<bool> {
        let Some(link) = self.entries.get_mut(uid) else {
            return Ok(false);
        };
        link.active = false;
        self.save()?;
        Ok(true)
    }

    fn save(&self) -> SolarResult<()> {
        let bytes = serde_json::to_vec(&self.entries)
            .map_err(|_| SolarError::invalid("solar.error.services.links"))?;
        let temp = self.path.with_extension("tmp");
        fs::write(&temp, bytes)
            .and_then(|()| fs::rename(&temp, &self.path))
            .map_err(|e| SolarError::io("solar.error.services.links_write", &e))
    }
}
