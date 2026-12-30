mod bridge;
mod chat;
mod consent;
mod exec;
mod fs;
mod jobs;
mod project;
mod system;

use serde::de::DeserializeOwned;
use serde_json::Value;
use solar_domain::{ProjectId, SolarError, SolarResult};

use crate::app::{Api, unauthorized};
use crate::session::{Session, SessionScope};

pub fn parse<T: DeserializeOwned>(params: Value) -> SolarResult<T> {
    let params = if params.is_null() {
        Value::Object(serde_json::Map::new())
    } else {
        params
    };
    serde_json::from_value(params).map_err(|_| SolarError::invalid("solar.error.api.params"))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub fn none(params: Value) -> SolarResult<()> {
    parse::<Empty>(params).map(|_| ())
}

pub fn project_id(text: &str) -> SolarResult<ProjectId> {
    ProjectId::parse(text)
}

fn scope_of(method: &str) -> Option<SessionScope> {
    match method {
        "system.info" | "system.health" | "project.list" | "project.get" | "fs.list"
        | "fs.read" | "chat.list" | "chat.load" | "bridge.catalog" | "bridge.plan" => {
            Some(SessionScope::Read)
        }
        "job.list" => Some(SessionScope::Read),
        "job.submit" | "job.cancel" | "job.resume" | "project.create" | "fs.write" | "fs.mkdir"
        | "fs.remove" | "chat.create" | "chat.send" | "chat.reply" => Some(SessionScope::Write),
        "exec.run" | "exec.shell" | "exec.install" | "bridge.run" => Some(SessionScope::Exec),
        "consent.pending" | "consent.answer" => Some(SessionScope::Consent),
        "project.set_mode" => Some(SessionScope::Admin),
        _ => None,
    }
}

pub fn dispatch(api: &Api, session: &Session, method: &str, params: Value) -> SolarResult<Value> {
    let scope = scope_of(method).ok_or(SolarError::not_found("solar.error.api.method"))?;
    if !session.scopes.contains(&scope) {
        return Err(unauthorized());
    }
    if matches!(
        method,
        "system.info" | "system.health" | "project.list" | "consent.pending"
    ) {
        none(params.clone())?;
    }
    if matches!(
        method,
        "system.info" | "system.health" | "project.list" | "consent.pending"
    ) {
        none(params.clone())?;
    }
    match method {
        "system.info" => Ok(system::info()),
        "system.health" => system::health(api),
        "project.create" => project::create(api, params),
        "project.list" => project::list(api),
        "project.get" => project::get(api, params),
        "project.set_mode" => project::set_mode(api, session, params),
        "fs.list" => fs::list(api, session, params),
        "fs.read" => fs::read(api, session, params),
        "fs.write" => fs::write(api, session, params),
        "fs.mkdir" => fs::mkdir(api, session, params),
        "fs.remove" => fs::remove(api, session, params),
        "exec.run" => exec::run(api, session, params),
        "exec.shell" => exec::shell(api, session, params),
        "exec.install" => exec::install(api, session, params),
        "bridge.catalog" => bridge::catalog(api, params),
        "bridge.plan" => bridge::plan(api, params),
        "bridge.run" => bridge::run(api, session, params),
        "chat.create" => chat::create(api, params),
        "chat.list" => chat::list(api, params),
        "chat.load" => chat::load(api, params),
        "chat.send" => chat::send(api, params),
        "chat.reply" => chat::reply(api, params),
        "job.list" => jobs::list(api, params),
        "job.submit" => jobs::submit(api, params),
        "job.cancel" => jobs::cancel(api, params),
        "job.resume" => jobs::resume(api, session, params),
        "consent.pending" => Ok(consent::pending(api)),
        "consent.answer" => consent::answer(api, session, params),
        _ => Err(SolarError::not_found("solar.error.api.method")),
    }
}
