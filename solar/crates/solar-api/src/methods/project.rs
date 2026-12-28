use serde::Deserialize;
use serde_json::{Value, json};
use solar_domain::{ExecMode, Project, SolarError, SolarResult};

use super::{parse, project_id};
use crate::app::Api;
use crate::session::{Actor, Session};

const MAX_DIRECT_MINUTES: u64 = 480;
const DEFAULT_DIRECT_MINUTES: u64 = 60;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ById {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetMode {
    id: String,
    mode: ExecMode,
    #[serde(default)]
    minutes: Option<u64>,
}

fn view(project: &Project) -> Value {
    json!({
        "id": project.id.to_string(),
        "name": project.name.as_str(),
        "mode": project.mode,
        "created_ms": project.created_ms,
    })
}

pub fn create(api: &Api, params: Value) -> SolarResult<Value> {
    let p: Create = parse(params)?;
    Ok(view(&api.store.create(&p.name)?))
}

pub fn list(api: &Api) -> SolarResult<Value> {
    let listing = api.store.list()?;
    Ok(json!({
        "projects": listing.projects.iter().map(view).collect::<Vec<_>>(),
        "damaged": listing.damaged.len(),
    }))
}

pub fn get(api: &Api, params: Value) -> SolarResult<Value> {
    let p: ById = parse(params)?;
    Ok(view(&api.store.get(project_id(&p.id)?)?))
}

pub fn set_mode(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: SetMode = parse(params)?;
    let id = project_id(&p.id)?;
    if p.mode == ExecMode::Direct {
        if session.actor != Actor::User {
            return Err(SolarError::denied("solar.error.api.direct_user_only"));
        }
        let minutes = p.minutes.unwrap_or(DEFAULT_DIRECT_MINUTES);
        if minutes == 0 || minutes > MAX_DIRECT_MINUTES {
            return Err(SolarError::invalid("solar.error.api.direct_minutes"));
        }
        let until = api
            .clock
            .now_ms()
            .saturating_add(minutes.saturating_mul(60_000));
        let project = api.store.set_mode(id, ExecMode::Direct)?;
        api.set_direct(id, Some(until));
        return Ok(view(&project));
    }
    api.set_direct(id, None);
    Ok(view(&api.store.set_mode(id, ExecMode::Sandbox)?))
}
