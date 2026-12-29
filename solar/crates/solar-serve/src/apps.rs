use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ed25519_dalek::SigningKey;
use solar_apps::{AppKind, AppManifest, AppState, Registry, Version};
use solar_domain::{Entropy, SolarError, SolarResult};

use crate::fsutil::{read_optional, write_atomic};

const FILE: &str = "apps.json";

pub type SharedApps = Arc<Mutex<Registry>>;

pub const CONSOLE: &str = "solar.console";
pub const WIDGETS: &str = "solar.widgets";
pub const NODES: &str = "solar.nodes";
pub const MEMORY: &str = "solar.memory";
pub const EVENTS: &str = "solar.events";

const BUILTIN: [(&str, AppKind, &[&str]); 5] = [
    (CONSOLE, AppKind::Service, &["net.lan", "auth.webauthn"]),
    (WIDGETS, AppKind::Page, &["data.read"]),
    (NODES, AppKind::Service, &["nodes.read"]),
    (MEMORY, AppKind::Library, &["memory.read"]),
    (EVENTS, AppKind::Library, &["events.read"]),
];

pub fn lock(apps: &SharedApps) -> MutexGuard<'_, Registry> {
    apps.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn boot(entropy: &dyn Entropy) -> SolarResult<SharedApps> {
    let mut seed = [0u8; 32];
    entropy.fill(&mut seed)?;
    let mut registry = Registry::new(SigningKey::from_bytes(&seed).verifying_key());
    for (id, kind, capabilities) in BUILTIN {
        registry.install_builtin(
            AppManifest {
                id: id.to_owned(),
                name_key: format!("apps.{id}"),
                version: Version::parse(env!("CARGO_PKG_VERSION"))?,
                kind,
                capabilities: capabilities.iter().map(|c| (*c).to_owned()).collect(),
            },
            AppState::Running,
        )?;
    }
    Ok(Arc::new(Mutex::new(registry)))
}

pub fn parse_states(raw: &[u8]) -> SolarResult<BTreeMap<String, bool>> {
    serde_json::from_slice(raw).map_err(|_| SolarError::integrity("solar.error.serve.state_format"))
}

pub fn apply_states(apps: &SharedApps, states: &BTreeMap<String, bool>) {
    let mut registry = lock(apps);
    for (id, running) in states {
        let _ = if *running {
            registry.start(id)
        } else if id == CONSOLE {
            Ok(())
        } else {
            registry.stop(id)
        };
    }
}

pub fn load(dir: &Path, apps: &SharedApps) -> SolarResult<()> {
    if let Some(raw) = read_optional(&dir.join(FILE))? {
        apply_states(apps, &parse_states(&raw)?);
    }
    Ok(())
}

pub fn save(dir: &Path, apps: &SharedApps) -> SolarResult<()> {
    let states: BTreeMap<String, bool> = lock(apps)
        .list()
        .into_iter()
        .map(|app| (app.id, app.state == AppState::Running))
        .collect();
    let bytes = serde_json::to_vec_pretty(&states)
        .map_err(|_| SolarError::invalid("solar.error.serve.state_format"))?;
    write_atomic(dir, FILE, &bytes)
}
