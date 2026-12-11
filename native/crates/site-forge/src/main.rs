#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use serde::Deserialize;
use serde_json::{Value, json};
use site_forge::{CSP, ForgeError, ForgeResult, Site, build, write};

const MAX_JOB_BYTES: u64 = 512 << 10;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    site: Value,
    out_dir: PathBuf,
}

fn run() -> ForgeResult<Value> {
    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_JOB_BYTES.saturating_add(1))
        .read_to_string(&mut raw)
        .map_err(|_| ForgeError::Malformed)?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > MAX_JOB_BYTES {
        return Err(ForgeError::Budget);
    }
    let job: Job = serde_json::from_str(&raw).map_err(|_| ForgeError::Malformed)?;
    let site = Site::parse(&job.site.to_string())?;
    let files = build(&site)?;
    let built = write(&job.out_dir, &files)?;
    Ok(json!({"status": "success", "files": built, "pages": site.slugs(), "csp": CSP}))
}

fn main() -> ExitCode {
    let (value, code) = match run() {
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
