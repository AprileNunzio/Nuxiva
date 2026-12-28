use serde::Deserialize;
use serde_json::{Value, json};
use solar_domain::{ErrorKind, SolarError};

pub const MAX_FRAME: usize = 1 << 20;
pub const MAX_JSON_DEPTH: usize = 32;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

pub fn depth_ok(bytes: &[u8]) -> bool {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for &b in bytes {
        if in_string {
            match (escaped, b) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth = depth.saturating_add(1);
                if depth > MAX_JSON_DEPTH {
                    return false;
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    true
}

pub const fn code_for(kind: ErrorKind) -> i64 {
    match kind {
        ErrorKind::Invalid => -32602,
        ErrorKind::NotFound => -32004,
        ErrorKind::Denied => -32003,
        ErrorKind::Conflict => -32009,
        ErrorKind::Limit => -32005,
        ErrorKind::Integrity => -32006,
        ErrorKind::Io | ErrorKind::Crypto => -32000,
    }
}

pub fn failure(id: &Value, code: i64, key: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": key, "data": {"key": key}}})
}

pub fn failure_from(id: &Value, error: &SolarError) -> Value {
    failure(id, code_for(error.kind()), error.key())
}

pub fn success(id: &Value, result: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

pub fn valid_id(id: &Value) -> bool {
    matches!(id, Value::Null | Value::Number(_) | Value::String(_))
}
