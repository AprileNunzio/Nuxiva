use std::sync::{Mutex, MutexGuard};

use serde::Deserialize;
use serde_json::{Value, json};
use solar_domain::{JobId, Label, SolarError, SolarResult};
use solar_guard::Actor;
use solar_jobs::{Class, Engine, JobRecord, JobSpec, Payload};

use super::{parse, project_id};
use crate::app::Api;
use crate::session::Session;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListParams {
    project: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitParams {
    project: String,
    title: String,
    class: Class,
    plan: String,
    has_effects: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CancelParams {
    job: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResumeParams {
    job: String,
    #[serde(default)]
    confirmed: bool,
}

fn engine(api: &Api) -> SolarResult<MutexGuard<'_, Engine>> {
    let shared: &Mutex<Engine> = api
        .jobs
        .as_deref()
        .ok_or(SolarError::not_found("solar.error.api.jobs_off"))?;
    Ok(shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner))
}

fn view(record: &JobRecord) -> Value {
    json!({
        "id": record.id.to_string(),
        "project": record.spec.project.to_string(),
        "title": record.spec.title.as_str(),
        "class": record.spec.class,
        "state": record.state,
        "reason": record.reason,
        "summary": record.summary,
        "error_key": record.error_key,
        "has_effects": record.spec.has_effects,
        "submitted_ms": record.submitted_ms,
    })
}

pub fn list(api: &Api, params: Value) -> SolarResult<Value> {
    let p: ListParams = parse(params)?;
    let project = p.project.as_deref().map(project_id).transpose()?;
    let engine = engine(api)?;
    Ok(json!({"jobs": engine.list(project).into_iter().map(view).collect::<Vec<_>>()}))
}

pub fn submit(api: &Api, params: Value) -> SolarResult<Value> {
    let p: SubmitParams = parse(params)?;
    let spec = JobSpec {
        project: project_id(&p.project)?,
        title: Label::parse(&p.title)?,
        class: p.class,
        payload: Payload::Plan { plan: p.plan },
        deadline_ms: None,
        has_effects: p.has_effects,
    };
    api.store.get(spec.project)?;
    let id = engine(api)?.submit(spec)?;
    Ok(json!({"id": id.to_string()}))
}

pub fn cancel(api: &Api, params: Value) -> SolarResult<Value> {
    let p: CancelParams = parse(params)?;
    engine(api)?.cancel(JobId::parse(&p.job)?)?;
    Ok(json!({"ok": true}))
}

pub fn resume(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: ResumeParams = parse(params)?;
    if p.confirmed && session.actor != Actor::User {
        return Err(SolarError::denied("solar.error.api.consent_user_only"));
    }
    let job = JobId::parse(&p.job)?;
    let mut engine = engine(api)?;
    if p.confirmed {
        engine.resume_confirmed(job)?;
    } else {
        engine.resume(job)?;
    }
    Ok(json!({"ok": true}))
}
