use serde_json::Value;

use crate::error::{EngError, EngResult};
use crate::report::Application;

pub fn number(map: &Value, key: &'static str, range: (f64, f64)) -> EngResult<f64> {
    let value = map
        .get(key)
        .and_then(Value::as_f64)
        .ok_or(EngError::BadField(key))?;
    if value.is_finite() && value >= range.0 && value <= range.1 {
        Ok(value)
    } else {
        Err(EngError::BadField(key))
    }
}

pub fn optional(map: &Value, key: &'static str, range: (f64, f64), default: f64) -> EngResult<f64> {
    if map.get(key).is_none_or(Value::is_null) {
        Ok(default)
    } else {
        number(map, key, range)
    }
}

pub fn maybe(map: &Value, key: &'static str, range: (f64, f64)) -> EngResult<Option<f64>> {
    if map.get(key).is_none_or(Value::is_null) {
        Ok(None)
    } else {
        number(map, key, range).map(Some)
    }
}

pub fn text<'a>(map: &'a Value, key: &'static str) -> EngResult<&'a str> {
    map.get(key)
        .and_then(Value::as_str)
        .ok_or(EngError::BadField(key))
}

pub fn list<'a>(map: &'a Value, key: &'static str, max: usize) -> EngResult<&'a [Value]> {
    let items = map
        .get(key)
        .and_then(Value::as_array)
        .ok_or(EngError::BadField(key))?;
    if items.is_empty() || items.len() > max {
        Err(EngError::BadField(key))
    } else {
        Ok(items)
    }
}

pub fn application(map: &Value) -> EngResult<Application> {
    match map.get("application").and_then(Value::as_str) {
        None | Some("general") => Ok(Application::General),
        Some("demonstration") => Ok(Application::Demonstration),
        Some("safety_critical") => Ok(Application::SafetyCritical),
        Some(_) => Err(EngError::BadField("application")),
    }
}
