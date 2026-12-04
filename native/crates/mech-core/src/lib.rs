#![forbid(unsafe_code)]
pub mod beam;
pub mod data;
pub mod error;
pub mod fastener;
pub mod report;
pub mod request;
pub mod section;

use serde_json::Value;

pub use error::{MechError, MechResult};

pub const MAX_INPUT: usize = 65_536;

pub fn evaluate(input: &str) -> MechResult<String> {
    if input.len() > MAX_INPUT {
        return Err(MechError::TooLarge);
    }
    let raw: Value = serde_json::from_str(input).map_err(|_| MechError::BadJson)?;
    let report = match raw.get("kind").and_then(Value::as_str) {
        Some("beam") => beam::evaluate(&raw)?,
        Some("bolt_group") => fastener::evaluate(&raw)?,
        _ => return Err(MechError::BadKind),
    };
    serde_json::to_string(&report).map_err(|_| MechError::BadJson)
}

#[cfg(test)]
mod tests;
