use std::io::Read;

use nuxiva_cam_net::Guard;
use nuxiva_cam_onvif::StdHttp;
use nuxiva_cam_proto::{AccessRequest, CamError};
use nuxiva_cam_ptz::{Command, execute};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    access: AccessRequest,
    #[serde(default)]
    profile: String,
    command: Command,
}

fn fail(error: &CamError) -> ! {
    println!(
        "{}",
        serde_json::json!({ "ok": false, "error": error.code() })
    );
    std::process::exit(0)
}

fn main() {
    let mut raw = String::new();
    if std::io::stdin()
        .take(8192)
        .read_to_string(&mut raw)
        .is_err()
    {
        fail(&CamError::InvalidInput);
    }
    let Ok(input) = serde_json::from_str::<Input>(&raw) else {
        fail(&CamError::InvalidInput)
    };
    let guard = Guard::from_request(&input.access).unwrap_or_else(|e| fail(&e));
    match execute(
        &StdHttp::default(),
        &guard,
        &input.access,
        &input.profile,
        &input.command,
    ) {
        Ok(out) => println!("{}", serde_json::json!(out)),
        Err(error) => fail(&error),
    }
}
