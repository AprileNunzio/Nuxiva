#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

use cad_bridge::{Budget, CadError, CadPlan, CadResult, Drawing, SCRIPT_NAME};
use serde_json::{Value, json};

const MAX_BYTES: u64 = 512 << 10;

fn plan() -> CadResult<Value> {
    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_BYTES.saturating_add(1))
        .read_to_string(&mut raw)
        .map_err(|_| CadError::Malformed)?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > MAX_BYTES {
        return Err(CadError::Budget);
    }
    let drawing = Drawing::parse(&raw)?;
    let plan = CadPlan::new(&drawing, Budget::default())?;
    Ok(json!({
        "status": "success",
        "script_name": SCRIPT_NAME,
        "script": plan.script,
        "expected": plan.expected,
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
