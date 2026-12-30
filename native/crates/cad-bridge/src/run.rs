use std::fs;
use std::path::Path;
use std::time::Duration;

use bridge_exec as exec;

use crate::drawing::Drawing;
use crate::error::{CadError, CadResult};
use crate::plan::{Budget, CadPlan, SCRIPT_NAME, SEED_NAME, argv};

pub fn execute(
    core_console: &str,
    seed_dwg: &Path,
    work: &Path,
    drawing: &Drawing,
    budget: Budget,
) -> CadResult<Vec<String>> {
    let plan = CadPlan::new(drawing, budget)?;
    fs::create_dir_all(work).map_err(|_| CadError::Malformed)?;
    fs::copy(seed_dwg, work.join(SEED_NAME)).map_err(|_| CadError::Malformed)?;
    fs::write(work.join(SCRIPT_NAME), plan.script.as_bytes()).map_err(|_| CadError::Malformed)?;
    let command = argv(core_console, SEED_NAME, SCRIPT_NAME);
    exec::run_checked(
        &command,
        work,
        Duration::from_secs(u64::from(plan.budget.wall_seconds)),
    )
    .map_err(|_| CadError::Invalid("run"))?;
    let produced = exec::produced(work, u64::from(plan.budget.output_bytes))
        .map_err(|_| CadError::Invalid("output"))?;
    if plan.missing(&produced).is_empty() {
        Ok(produced)
    } else {
        Err(CadError::Invalid("missing_output"))
    }
}
