use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use app_bridge::{App, Config, MAX_REQUEST_BYTES, Request};
use serde_json::{Value, json};
use solar_domain::{SolarError, SolarResult};
use solar_guard::Bridge;

#[derive(Debug)]
pub struct BridgeAdapter {
    config: Config,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub app: Bridge,
    pub operation: String,
}

const fn map_app(app: App) -> Bridge {
    match app {
        App::Godot => Bridge::Godot,
        App::Unity => Bridge::Unity,
        App::Unreal => Bridge::Unreal,
        App::Blender => Bridge::Blender,
        App::Autocad => Bridge::Autocad,
        App::Archicad => Bridge::Archicad,
        App::Freecad => Bridge::Freecad,
        App::Krita => Bridge::Krita,
        App::Ffmpeg => Bridge::Ffmpeg,
    }
}

fn reject(e: &app_bridge::LinkError) -> SolarError {
    SolarError::invalid("solar.error.bridge.rejected").with_detail(format!("{e:?}"))
}

pub fn target_of(request: &Value) -> SolarResult<Target> {
    let raw = serde_json::to_string(request)
        .map_err(|_| SolarError::invalid("solar.error.bridge.request"))?;
    if raw.len() > MAX_REQUEST_BYTES {
        return Err(SolarError::limit("solar.error.bridge.request"));
    }
    let parsed: Request = serde_json::from_str(&raw)
        .map_err(|_| SolarError::invalid("solar.error.bridge.request"))?;
    let operation = serde_json::to_value(parsed.op.kind())
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .ok_or(SolarError::invalid("solar.error.bridge.request"))?;
    Ok(Target {
        app: map_app(parsed.app),
        operation,
    })
}

impl BridgeAdapter {
    pub fn for_project(files_dir: &Path, apps: &BTreeMap<String, PathBuf>) -> SolarResult<Self> {
        let mut app_specs = serde_json::Map::new();
        for (name, exe) in apps {
            app_specs.insert(name.clone(), json!({"exe": exe}));
        }
        let spec = json!({
            "grants": [{"alias": "project", "root": files_dir, "access": "read_write"}],
            "apps": app_specs,
        });
        let config = Config::parse(&spec.to_string()).map_err(|e| reject(&e))?;
        Ok(Self { config })
    }

    #[must_use]
    pub fn catalog(&self) -> Value {
        app_bridge::catalog(Some(&self.config))
    }

    fn handle(&self, request: &Value, mode: &str) -> SolarResult<Value> {
        let mut forced = request.clone();
        let object = forced
            .as_object_mut()
            .ok_or(SolarError::invalid("solar.error.bridge.request"))?;
        object.insert("mode".to_owned(), json!(mode));
        let raw = serde_json::to_string(&forced)
            .map_err(|_| SolarError::invalid("solar.error.bridge.request"))?;
        app_bridge::handle(&self.config, &raw).map_err(|e| reject(&e))
    }

    pub fn plan(&self, request: &Value) -> SolarResult<Value> {
        self.handle(request, "plan")
    }

    pub fn run(&self, request: &Value) -> SolarResult<Value> {
        self.handle(request, "run")
    }
}
