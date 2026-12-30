use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use solar_api::{Api, ApiConfig};
use solar_domain::{Clock, Entropy, SolarError, SolarResult};
use solar_guard::{AuditChain, FileSink, read_file_entries};
use solar_jobs::{Engine, FileJournal};
use solar_overview::Workspace;
use solar_projects::ProjectStore;
use solar_vault::{KeySource, Vault};

use crate::controller::Controller;

pub fn data_dir() -> SolarResult<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    let base = base
        .filter(|p| p.is_absolute())
        .ok_or(SolarError::invalid("solar.error.shell.data_dir"))?;
    Ok(base.join("Nuxiva").join("Solar"))
}

pub fn open_controller(
    root: &Path,
    source: &dyn KeySource,
    clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
) -> SolarResult<Controller> {
    let vault = Arc::new(Vault::from_source(source, entropy.clone())?);
    let store = ProjectStore::open(&root.join("projects"), clock.clone(), entropy.clone())?;
    let audit_path = root.join("audit.log");
    let (entries, tip) = read_file_entries(&audit_path, &vault)?;
    let chain = AuditChain::resume(u64::try_from(entries.len()).unwrap_or(u64::MAX), tip);
    let journal = FileJournal::new(root.join("jobs.log"), Arc::clone(&vault));
    let engine = Engine::recover(Box::new(journal), Arc::clone(&clock), Arc::clone(&entropy))?;
    let api = Api::new(
        store,
        vault.clone(),
        clock,
        entropy,
        Box::new(FileSink::new(audit_path.clone(), Arc::clone(&vault))),
        chain,
        ApiConfig {
            consent_timeout: Duration::from_secs(60),
        },
    )
    .with_jobs(Arc::new(Mutex::new(engine)));
    Ok(Controller::new(api).with_audit(audit_path, vault))
}

pub fn open_workspace(
    root: &Path,
    source: &dyn KeySource,
    entropy: Arc<dyn Entropy>,
    now_ms: u64,
) -> SolarResult<Workspace> {
    let vault = Vault::from_source(source, entropy)?;
    Workspace::open(root, &vault, now_ms)
}

#[must_use]
pub fn model_from_env() -> Option<Arc<dyn solar_agents::ModelClient>> {
    let name = std::env::var("NUXIVA_SOLAR_MODEL").ok()?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let mut config = solar_ollama::OllamaConfig::local(name);
    config.timeout = Duration::from_secs(60);
    Some(Arc::new(solar_ollama::OllamaClient::new(config)))
}
