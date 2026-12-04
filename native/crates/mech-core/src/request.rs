use serde_json::Value;

use crate::data::{COUNT, LENGTH_MM, LOAD_N};
use crate::error::{MechError, MechResult};
use crate::report::Application;

pub fn number(map: &Value, key: &'static str, range: (f64, f64)) -> MechResult<f64> {
    let value = map
        .get(key)
        .and_then(Value::as_f64)
        .ok_or(MechError::BadField(key))?;
    if value.is_finite() && value >= range.0 && value <= range.1 {
        Ok(value)
    } else {
        Err(MechError::BadField(key))
    }
}

pub fn optional(
    map: &Value,
    key: &'static str,
    range: (f64, f64),
    default: f64,
) -> MechResult<f64> {
    if map.get(key).is_none_or(Value::is_null) {
        Ok(default)
    } else {
        number(map, key, range)
    }
}

pub fn length(map: &Value, key: &'static str) -> MechResult<f64> {
    number(map, key, LENGTH_MM)
}

pub fn load(map: &Value, key: &'static str) -> MechResult<f64> {
    number(map, key, LOAD_N)
}

pub fn count(map: &Value, key: &'static str) -> MechResult<f64> {
    number(map, key, COUNT).map(f64::round)
}

pub fn text<'a>(map: &'a Value, key: &'static str) -> MechResult<&'a str> {
    map.get(key)
        .and_then(Value::as_str)
        .ok_or(MechError::BadField(key))
}

pub fn application(map: &Value) -> MechResult<Application> {
    match map.get("application").and_then(Value::as_str) {
        None | Some("general") => Ok(Application::General),
        Some("demonstration") => Ok(Application::Demonstration),
        Some("safety_critical") => Ok(Application::SafetyCritical),
        Some(_) => Err(MechError::BadField("application")),
    }
}
