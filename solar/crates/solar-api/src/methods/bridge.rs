use serde::Deserialize;
use serde_json::{Value, json};
use solar_bridge::{BridgeAdapter, target_of};
use solar_domain::{ProjectId, SolarResult};
use solar_guard::Capability;

use super::{parse, project_id};
use crate::app::Api;
use crate::session::Session;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    project: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    project: String,
    request: Value,
}

fn adapter(api: &Api, id: ProjectId) -> SolarResult<BridgeAdapter> {
    let files = api.store.files(id)?.resolve("")?;
    BridgeAdapter::for_project(&files, &api.bridge_apps)
}

pub fn catalog(api: &Api, params: Value) -> SolarResult<Value> {
    let p: Catalog = parse(params)?;
    Ok(adapter(api, project_id(&p.project)?)?.catalog())
}

pub fn plan(api: &Api, params: Value) -> SolarResult<Value> {
    let p: Request = parse(params)?;
    adapter(api, project_id(&p.project)?)?.plan(&p.request)
}

pub fn run(api: &Api, session: &Session, params: Value) -> SolarResult<Value> {
    let p: Request = parse(params)?;
    let id = project_id(&p.project)?;
    let target = target_of(&p.request)?;
    let capability = Capability::bridge(target.app, &target.operation)?;
    api.authorize(session, id, &capability)?;
    let result = adapter(api, id).and_then(|a| a.run(&p.request));
    api.report(session, id, &capability, result.is_ok())?;
    Ok(json!({"result": result?}))
}
