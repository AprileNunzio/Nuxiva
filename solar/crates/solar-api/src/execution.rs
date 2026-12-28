use std::sync::Arc;

use serde_json::{Value, json};
use solar_domain::{ExecMode, ProjectId, SolarError, SolarResult};
use solar_exec::{ExecBackend, Level, Limits, Outcome, Spec, Toolchains};
use solar_guard::{Authorization, Capability};

use crate::app::Api;
use crate::session::Session;

#[derive(Debug, Clone)]
pub struct ExecConfig {
    pub backend: Arc<dyn ExecBackend>,
    pub toolchains: Toolchains,
    pub limits: Limits,
}

fn required(mode: ExecMode) -> Level {
    match mode {
        ExecMode::Sandbox => Level::Contained,
        ExecMode::Direct => Level::Direct,
    }
}

pub fn view(outcome: &Outcome) -> Value {
    json!({
        "exit_code": outcome.exit_code,
        "stdout": String::from_utf8_lossy(&outcome.stdout),
        "stderr": String::from_utf8_lossy(&outcome.stderr),
        "truncated": outcome.truncated,
        "timed_out": outcome.timed_out,
        "duration_ms": outcome.duration_ms,
    })
}

pub fn execute(
    api: &Api,
    session: &Session,
    project: ProjectId,
    capability: &Capability,
    build: impl FnOnce(&ExecConfig, &std::path::Path) -> SolarResult<Spec>,
) -> SolarResult<Value> {
    let config = api
        .exec
        .as_ref()
        .ok_or(SolarError::not_found("solar.error.exec.unavailable"))?;
    let auth: Authorization = api.authorize(session, project, capability)?;
    if config.backend.level() < required(auth.mode) {
        api.report(session, project, capability, false)?;
        return Err(SolarError::denied("solar.error.exec.sandbox_unavailable"));
    }
    let dir = api.store.project_dir(project)?;
    let outcome = build(config, &dir).and_then(|spec| config.backend.run(&spec));
    api.report(
        session,
        project,
        capability,
        outcome.as_ref().is_ok_and(|o| o.exit_code == Some(0)),
    )?;
    outcome.map(|o| view(&o))
}
