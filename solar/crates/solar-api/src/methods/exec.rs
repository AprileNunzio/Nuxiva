use serde::Deserialize;
use serde_json::Value;
use solar_domain::{SolarError, SolarResult};
use solar_exec::{plan_install, plan_script, plan_shell};
use solar_guard::{Capability, Interpreter, Manager, Shell};

use super::{parse, project_id};
use crate::app::Api;
use crate::execution::execute;
use crate::session::Session;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    project: String,
    interpreter: Interpreter,
    file: String,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShellParams {
    project: String,
    shell: Shell,
    line: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Install {
    project: String,
    manager: Manager,
    name: String,
    version: String,
}

pub fn run(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: Run = parse(params)?;
    let id = project_id(&p.project)?;
    let capability = Capability::run_script(p.interpreter, &p.file)?;
    let files = api.store.files(id)?;
    let script = files.resolve(&p.file)?;
    if !script.is_file() {
        return Err(SolarError::not_found("solar.error.exec.script_missing"));
    }
    execute(api, session, id, &capability, |config, dir| {
        plan_script(&config.toolchains, dir, &capability, &p.args, config.limits)
    })
}

pub fn shell(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: ShellParams = parse(params)?;
    let id = project_id(&p.project)?;
    let capability = Capability::run_shell(p.shell, &p.line)?;
    execute(api, session, id, &capability, |config, dir| {
        plan_shell(&config.toolchains, dir, &capability, config.limits)
    })
}

pub fn install(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: Install = parse(params)?;
    let id = project_id(&p.project)?;
    let capability = Capability::install_package(p.manager, &p.name, &p.version)?;
    execute(api, session, id, &capability, |config, dir| {
        plan_install(&config.toolchains, dir, &capability, config.limits)
    })
}
