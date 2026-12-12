#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

use nuxiva_cam_hwscan::{plan, probe};

const MAX_INPUT: u64 = 4096;

fn main() -> ExitCode {
    let mut raw = String::new();
    if std::io::stdin()
        .take(MAX_INPUT)
        .read_to_string(&mut raw)
        .is_err()
    {
        return ExitCode::from(2);
    }
    let paths: Vec<String> = serde_json::from_str::<Vec<String>>(raw.trim()).unwrap_or_default();
    let inventory = probe::collect(&paths);
    let report = serde_json::json!({ "inventory": inventory, "plan": plan(&inventory) });
    let mut out = std::io::stdout().lock();
    match writeln!(out, "{report}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(1),
    }
}
