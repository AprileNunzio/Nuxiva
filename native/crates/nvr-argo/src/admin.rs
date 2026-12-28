use std::io::Read;
use std::path::Path;

use nuxiva_nvr_settings::NvrSettings;
use serde::Deserialize;

use crate::error::{ArgoError, ArgoResult};
use crate::keys::{load_ring, master};
use crate::reader::{SearchRequest, events, load_journal, run_search};
use crate::settings_io;

const MAX_PATCH: u64 = 4096;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    pub mode: Option<String>,
    pub language: Option<String>,
    pub biometrics: Option<bool>,
    pub nuxiva_integration: Option<bool>,
    pub mqtt: Option<bool>,
    pub telegram_enabled: Option<bool>,
    pub telegram_token: Option<String>,
    pub telegram_chat: Option<String>,
}

fn load(state: &Path) -> ArgoResult<(NvrSettings, [u8; 32])> {
    let key = master(&state.join("master.key"))?;
    let settings = settings_io::load(
        &state.join("settings.bin"),
        &key,
        "/var/lib/nuxiva/nvrd/segments",
    )?;
    Ok((settings, *key))
}

fn redacted(settings: &NvrSettings) -> ArgoResult<String> {
    let mut value = serde_json::to_value(settings).map_err(|_| ArgoError::Settings)?;
    let view = serde_json::json!({
        "enabled": settings.telegram.enabled,
        "configured": !settings.telegram.token.is_empty(),
        "chat": settings.telegram.chat,
    });
    value
        .as_object_mut()
        .ok_or(ArgoError::Settings)?
        .insert("telegram".to_owned(), view);
    serde_json::to_string(&value).map_err(|_| ArgoError::Settings)
}

pub fn show(state: &Path) -> ArgoResult<String> {
    let (settings, _) = load(state)?;
    redacted(&settings)
}

pub fn apply(settings: &mut NvrSettings, patch: Patch) {
    if let Some(v) = patch.mode {
        settings.mode = v;
    }
    if let Some(v) = patch.language {
        settings.language = v;
    }
    if let Some(v) = patch.biometrics {
        settings.biometrics = v;
    }
    if let Some(v) = patch.nuxiva_integration {
        settings.integration.nuxiva = v;
    }
    if let Some(v) = patch.mqtt {
        settings.integration.mqtt = v;
    }
    if let Some(v) = patch.telegram_enabled {
        settings.telegram.enabled = v;
    }
    if let Some(v) = patch.telegram_token {
        settings.telegram.token = v;
    }
    if let Some(v) = patch.telegram_chat {
        settings.telegram.chat = v;
    }
}

pub fn set<R: Read>(state: &Path, input: R) -> ArgoResult<String> {
    let mut raw = String::new();
    input
        .take(MAX_PATCH)
        .read_to_string(&mut raw)
        .map_err(|_| ArgoError::Io)?;
    let patch: Patch = serde_json::from_str(&raw).map_err(|_| ArgoError::Settings)?;
    let (mut settings, key) = load(state)?;
    apply(&mut settings, patch);
    settings.validate().map_err(|_| ArgoError::Settings)?;
    settings_io::save(&state.join("settings.bin"), &settings, &key)?;
    redacted(&settings)
}

fn open_state(state: &Path) -> ArgoResult<(nuxiva_nvr_store::Journal, nuxiva_nvr_store::KeyRing)> {
    let key = master(&state.join("master.key"))?;
    let ring = load_ring(&state.join("keys.json"), &key)?;
    let journal = load_journal(&state.join("journal.ndjson"))?;
    Ok((journal, ring))
}

pub fn list_events(state: &Path, limit: usize) -> ArgoResult<String> {
    let (journal, ring) = open_state(state)?;
    let all = events(&journal, &ring);
    let page: Vec<_> = all.into_iter().take(limit.clamp(1, 200)).collect();
    serde_json::to_string(&serde_json::json!({ "events": page })).map_err(|_| ArgoError::Io)
}

pub fn search_events<R: Read>(state: &Path, input: R) -> ArgoResult<String> {
    let mut raw = String::new();
    input
        .take(MAX_PATCH)
        .read_to_string(&mut raw)
        .map_err(|_| ArgoError::Io)?;
    let request: SearchRequest = serde_json::from_str(&raw).map_err(|_| ArgoError::Settings)?;
    let (journal, ring) = open_state(state)?;
    let hits = run_search(&events(&journal, &ring), &request);
    serde_json::to_string(&serde_json::json!({ "hits": hits })).map_err(|_| ArgoError::Io)
}

pub fn publish_plan(state: &Path, since_ms: u64) -> ArgoResult<String> {
    let (journal, ring) = open_state(state)?;
    let all = events(&journal, &ring);
    let messages = crate::publish::plan(&all, since_ms, &|camera: &str| camera.to_owned());
    serde_json::to_string(&serde_json::json!({ "messages": messages })).map_err(|_| ArgoError::Io)
}

pub fn telegram_plan(state: &Path, since_ms: u64) -> ArgoResult<String> {
    let (settings, _) = load(state)?;
    if !settings.telegram.enabled {
        return Ok(serde_json::json!({ "enabled": false }).to_string());
    }
    let (journal, ring) = open_state(state)?;
    let all = events(&journal, &ring);
    let texts = crate::telegram::texts(&all, since_ms, &settings.language);
    serde_json::to_string(&serde_json::json!({
        "enabled": true,
        "token": settings.telegram.token,
        "chat": settings.telegram.chat,
        "texts": texts,
    }))
    .map_err(|_| ArgoError::Io)
}
