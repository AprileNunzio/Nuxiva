use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::VerifyingKey;
use serde::Serialize;
use solar_domain::{SolarError, SolarResult};

use crate::manifest::{AppKind, AppManifest, SignedManifest};
use crate::version::Version;

const MAX_APPS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppState {
    Stopped,
    Running,
}

#[derive(Debug, Clone)]
struct Installed {
    manifest: AppManifest,
    state: AppState,
    approved: BTreeSet<String>,
    restore_point: Option<AppManifest>,
    floor: Version,
    builtin: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppView {
    pub id: String,
    pub name_key: String,
    pub version: String,
    pub kind: AppKind,
    pub state: AppState,
    pub capabilities: Vec<String>,
    pub builtin: bool,
    pub restore_point: Option<String>,
}

#[derive(Debug)]
pub struct Registry {
    trusted: VerifyingKey,
    apps: BTreeMap<String, Installed>,
}

impl Registry {
    #[must_use]
    pub const fn new(trusted: VerifyingKey) -> Self {
        Self {
            trusted,
            apps: BTreeMap::new(),
        }
    }

    pub fn install_builtin(&mut self, manifest: AppManifest, state: AppState) -> SolarResult<()> {
        manifest.validate()?;
        self.insert(manifest, state, true)
    }

    fn insert(&mut self, manifest: AppManifest, state: AppState, builtin: bool) -> SolarResult<()> {
        if self.apps.contains_key(&manifest.id) {
            return Err(SolarError::conflict("solar.error.apps.installed"));
        }
        if self.apps.len() >= MAX_APPS {
            return Err(SolarError::limit("solar.error.apps.too_many"));
        }
        let approved = manifest.capabilities.iter().cloned().collect();
        let floor = manifest.version;
        self.apps.insert(
            manifest.id.clone(),
            Installed {
                manifest,
                state,
                approved,
                restore_point: None,
                floor,
                builtin,
            },
        );
        Ok(())
    }

    pub fn install(&mut self, signed: &SignedManifest, approved: &[String]) -> SolarResult<()> {
        signed.verify(&self.trusted)?;
        let declared: BTreeSet<&String> = signed.manifest.capabilities.iter().collect();
        let granted: BTreeSet<&String> = approved.iter().collect();
        if declared != granted {
            return Err(SolarError::denied("solar.error.apps.capabilities"));
        }
        self.insert(signed.manifest.clone(), AppState::Stopped, false)
    }

    fn entry(&mut self, id: &str) -> SolarResult<&mut Installed> {
        self.apps
            .get_mut(id)
            .ok_or_else(|| SolarError::not_found("solar.error.apps.unknown"))
    }

    pub fn start(&mut self, id: &str) -> SolarResult<()> {
        self.entry(id)?.state = AppState::Running;
        Ok(())
    }

    pub fn stop(&mut self, id: &str) -> SolarResult<()> {
        self.entry(id)?.state = AppState::Stopped;
        Ok(())
    }

    #[must_use]
    pub fn is_running(&self, id: &str) -> bool {
        self.apps
            .get(id)
            .is_some_and(|a| a.state == AppState::Running)
    }

    pub fn update(&mut self, signed: &SignedManifest, approved: &[String]) -> SolarResult<()> {
        signed.verify(&self.trusted)?;
        let current = self.entry(&signed.manifest.id)?;
        if current.builtin {
            return Err(SolarError::denied("solar.error.apps.builtin"));
        }
        if signed.manifest.version <= current.floor {
            return Err(SolarError::denied("solar.error.apps.rollback"));
        }
        let new: BTreeSet<&String> = signed.manifest.capabilities.iter().collect();
        let known: BTreeSet<&String> = current.approved.iter().collect();
        let granted: BTreeSet<&String> = approved.iter().collect();
        if !new.is_subset(&known) && !new.is_subset(&granted) {
            return Err(SolarError::denied("solar.error.apps.capabilities"));
        }
        current.restore_point = Some(current.manifest.clone());
        current.floor = signed.manifest.version;
        current.approved = signed.manifest.capabilities.iter().cloned().collect();
        current.manifest = signed.manifest.clone();
        Ok(())
    }

    pub fn restore(&mut self, id: &str) -> SolarResult<()> {
        let current = self.entry(id)?;
        let point = current
            .restore_point
            .take()
            .ok_or_else(|| SolarError::not_found("solar.error.apps.no_restore_point"))?;
        current.approved = point.capabilities.iter().cloned().collect();
        current.manifest = point;
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> SolarResult<()> {
        let current = self.entry(id)?;
        if current.builtin {
            return Err(SolarError::denied("solar.error.apps.builtin"));
        }
        self.apps.remove(id);
        Ok(())
    }

    #[must_use]
    pub fn list(&self) -> Vec<AppView> {
        self.apps
            .values()
            .map(|a| AppView {
                id: a.manifest.id.clone(),
                name_key: a.manifest.name_key.clone(),
                version: a.manifest.version.to_string(),
                kind: a.manifest.kind,
                state: a.state,
                capabilities: a.manifest.capabilities.clone(),
                builtin: a.builtin,
                restore_point: a.restore_point.as_ref().map(|m| m.version.to_string()),
            })
            .collect()
    }
}
