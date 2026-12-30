use std::fs;
use std::path::Path;
use std::time::Duration;

use bridge_exec as exec;

use crate::error::{BridgeError, BridgeResult};
use crate::plan::{RENDER_SCRIPT, RenderPlan, SCENE_NAME, SCRIPT_NAME, argv};

pub fn execute(blender: &str, work: &Path, plan: &RenderPlan) -> BridgeResult<Vec<String>> {
    fs::create_dir_all(work).map_err(|_| BridgeError::Malformed)?;
    fs::write(work.join(SCRIPT_NAME), RENDER_SCRIPT).map_err(|_| BridgeError::Malformed)?;
    fs::write(work.join(SCENE_NAME), plan.scene_json.as_bytes())
        .map_err(|_| BridgeError::Malformed)?;
    let command = argv(blender, SCRIPT_NAME, SCENE_NAME, ".");
    exec::run_checked(
        &command,
        work,
        Duration::from_secs(u64::from(plan.budget.wall_seconds)),
    )
    .map_err(|_| BridgeError::Invalid("run"))?;
    let produced = exec::produced(work, u64::from(plan.budget.output_bytes))
        .map_err(|_| BridgeError::Invalid("output"))?;
    let refs: Vec<&str> = produced.iter().map(String::as_str).collect();
    if plan.missing(&refs).is_empty() {
        Ok(produced)
    } else {
        Err(BridgeError::Invalid("missing_output"))
    }
}
