#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use app_bridge::{Config, LinkError, LinkResult, MAX_REQUEST_BYTES, catalog, handle};
use serde_json::{Value, json};

fn config() -> LinkResult<Config> {
    let path = std::env::var_os("NUXIVA_APP_BRIDGE_CONFIG").ok_or(LinkError::Missing("config"))?;
    Config::load(&PathBuf::from(path))
}

fn request() -> LinkResult<String> {
    let mut raw = String::new();
    std::io::stdin()
        .take(
            u64::try_from(MAX_REQUEST_BYTES)
                .unwrap_or(u64::MAX)
                .saturating_add(1),
        )
        .read_to_string(&mut raw)
        .map_err(|_| LinkError::Malformed)?;
    Ok(raw)
}

fn run() -> LinkResult<Value> {
    if std::env::args().nth(1).as_deref() == Some("--catalog") {
        return Ok(catalog(config().ok().as_ref()));
    }
    let config = config()?;
    handle(&config, &request()?)
}

fn main() -> ExitCode {
    let (value, code) = match run() {
        Ok(value) => {
            let ok = value.get("status").and_then(Value::as_str) == Some("success");
            (
                value,
                if ok {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(3)
                },
            )
        }
        Err(error) => (
            json!({"status": "error", "error": error.to_string()}),
            ExitCode::from(2),
        ),
    };
    let mut out = std::io::stdout().lock();
    drop(writeln!(out, "{value}"));
    code
}
