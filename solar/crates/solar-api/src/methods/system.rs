use serde_json::{Value, json};
use solar_domain::SolarResult;

use crate::app::{API_VERSION, Api};

pub fn info() -> Value {
    json!({"name": "nuxiva-solar", "api_version": API_VERSION})
}

pub fn health(api: &Api) -> SolarResult<Value> {
    let listing = api.store.list()?;
    Ok(
        json!({"ok": listing.damaged.is_empty(), "projects": listing.projects.len(), "damaged": listing.damaged.len()}),
    )
}
