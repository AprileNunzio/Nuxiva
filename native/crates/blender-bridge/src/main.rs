#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

use blender_bridge::{BridgeError, BridgeResult, Budget, RENDER_SCRIPT, RenderPlan, Scene};
use serde_json::{Value, json};

const MAX_SCENE_BYTES: u64 = 256 << 10;

fn plan() -> BridgeResult<Value> {
    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_SCENE_BYTES.saturating_add(1))
        .read_to_string(&mut raw)
        .map_err(|_| BridgeError::Malformed)?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > MAX_SCENE_BYTES {
        return Err(BridgeError::Budget);
    }
    let scene = Scene::parse(&raw)?;
    let plan = RenderPlan::new(&scene, Budget::default())?;
    Ok(json!({
        "status": "success",
        "scene_json": plan.scene_json,
        "expected": plan.expected,
        "script": RENDER_SCRIPT,
        "budget": plan.budget,
    }))
}

fn main() -> ExitCode {
    let (value, code) = match plan() {
        Ok(value) => (value, ExitCode::SUCCESS),
        Err(error) => (
            json!({"status": "error", "error": error.to_string()}),
            ExitCode::from(2),
        ),
    };
    let mut out = std::io::stdout().lock();
    drop(writeln!(out, "{value}"));
    code
}
