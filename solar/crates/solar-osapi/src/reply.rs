use serde::Serialize;
use solar_console::ApiReply;
use solar_domain::{ErrorKind, SolarError};

pub fn json<T: Serialize>(status: u16, value: &T) -> ApiReply {
    let body = serde_json::to_string(value)
        .unwrap_or_else(|_| r#"{"error":"solar.error.osapi.encode"}"#.to_owned());
    ApiReply {
        status,
        body,
        grant_session: false,
        subject: None,
        revoke: None,
    }
}

pub fn failure(error: &SolarError) -> ApiReply {
    let status = match error.kind() {
        ErrorKind::Invalid => 400,
        ErrorKind::Denied => 403,
        ErrorKind::NotFound => 404,
        ErrorKind::Conflict => 409,
        ErrorKind::Limit => 413,
        ErrorKind::Integrity | ErrorKind::Io | ErrorKind::Crypto => 500,
    };
    json(status, &serde_json::json!({ "error": error.key() }))
}

pub fn unauthorized() -> ApiReply {
    json(
        401,
        &serde_json::json!({ "error": "solar.error.console.unauthorized" }),
    )
}
