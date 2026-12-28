use serde::Deserialize;
use serde_json::{Value, json};
use solar_domain::{SolarError, SolarResult};
use solar_guard::Capability;

use super::{parse, project_id};
use crate::app::Api;
use crate::session::Session;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Path {
    project: String,
    #[serde(default)]
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Write {
    project: String,
    path: String,
    text: String,
}

fn done<T>(
    api: &Api,
    session: &Session,
    project: solar_domain::ProjectId,
    cap: &Capability,
    result: SolarResult<T>,
) -> SolarResult<T> {
    api.report(session, project, cap, result.is_ok())?;
    result
}

pub fn list(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: Path = parse(params)?;
    let id = project_id(&p.project)?;
    let shown = if p.path.is_empty() { "." } else { &p.path };
    let cap = Capability::read_file(shown)?;
    api.authorize(session, id, &cap)?;
    let result = api.store.files(id).and_then(|f| f.list(&p.path));
    let entries = done(api, session, id, &cap, result)?;
    Ok(
        json!({"entries": entries.iter().map(|e| json!({"name": e.name, "is_dir": e.is_dir, "len": e.len})).collect::<Vec<_>>()}),
    )
}

pub fn read(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: Path = parse(params)?;
    let id = project_id(&p.project)?;
    let cap = Capability::read_file(&p.path)?;
    api.authorize(session, id, &cap)?;
    let result = api.store.files(id).and_then(|f| f.read(&p.path));
    let bytes = done(api, session, id, &cap, result)?;
    let text =
        String::from_utf8(bytes).map_err(|_| SolarError::invalid("solar.error.fs.not_text"))?;
    Ok(json!({"text": text}))
}

pub fn write(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: Write = parse(params)?;
    let id = project_id(&p.project)?;
    let cap = Capability::write_file(&p.path)?;
    api.authorize(session, id, &cap)?;
    let result = api
        .store
        .files(id)
        .and_then(|f| f.write(&p.path, p.text.as_bytes()));
    done(api, session, id, &cap, result)?;
    Ok(json!({"ok": true}))
}

pub fn mkdir(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: Path = parse(params)?;
    let id = project_id(&p.project)?;
    let cap = Capability::write_file(&p.path)?;
    api.authorize(session, id, &cap)?;
    let result = api.store.files(id).and_then(|f| f.mkdir(&p.path));
    done(api, session, id, &cap, result)?;
    Ok(json!({"ok": true}))
}

pub fn remove(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: Path = parse(params)?;
    let id = project_id(&p.project)?;
    let cap = Capability::delete_file(&p.path)?;
    api.authorize(session, id, &cap)?;
    let result = api.store.files(id).and_then(|f| f.remove(&p.path));
    done(api, session, id, &cap, result)?;
    Ok(json!({"ok": true}))
}
