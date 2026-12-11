#![forbid(unsafe_code)]

pub mod cad;
pub mod config;
pub mod connectors;
mod error;
pub mod geometry;
pub mod media;
pub mod part;
pub mod plan;
pub mod request;
pub mod runner;
pub mod workspace;

pub use config::{AppConfig, AppSpec, Config, ConfigSpec};
pub use connectors::{Connector, Context, connector, plan};
pub use error::{LinkError, LinkResult};
pub use plan::{Arg, Invocation, Plan};
pub use request::{App, Mode, Op, OpKind, Request};
pub use workspace::{Access, GrantSpec, Location, Need, Workspace};

use serde_json::{Value, json};

pub const MAX_REQUEST_BYTES: usize = 512 << 10;

#[must_use]
pub fn catalog(config: Option<&Config>) -> Value {
    let apps: Vec<Value> = App::ALL
        .iter()
        .map(|app| {
            let c = connector(*app);
            let configured = config.and_then(|cfg| cfg.apps.get(app));
            json!({
                "app": app.id(),
                "ops": c.ops(),
                "imports": c.imports(),
                "configured": configured.is_some_and(|a| a.exe.is_some() || *app == App::Archicad),
            })
        })
        .collect();
    json!({"status": "success", "apps": apps})
}

pub fn handle(config: &Config, raw: &str) -> LinkResult<Value> {
    if raw.len() > MAX_REQUEST_BYTES {
        return Err(LinkError::Budget);
    }
    let request: Request = serde_json::from_str(raw).map_err(|_| LinkError::Malformed)?;
    let plan = connectors::plan(config, &request)?;
    match request.mode {
        Mode::Plan => Ok(json!({"status": "success", "mode": "plan", "plan": plan})),
        Mode::Run => runner::execute(&plan),
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp
)]
mod tests;
