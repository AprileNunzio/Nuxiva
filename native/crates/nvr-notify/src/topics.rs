use nuxiva_nvr_core::valid_id;
use serde_json::json;

const ROOT: &str = "nuxiva/nvr";

#[must_use]
pub fn event_topic(camera: &str, label: &str) -> Option<String> {
    (valid_id(camera) && valid_id(label)).then(|| format!("{ROOT}/{camera}/event/{label}"))
}

#[must_use]
pub fn state_topic(camera: &str) -> Option<String> {
    valid_id(camera).then(|| format!("{ROOT}/{camera}/state"))
}

#[must_use]
pub fn discovery_payload(camera: &str, label: &str, name: &str) -> Option<(String, String)> {
    let state = event_topic(camera, label)?;
    let clean: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
    let topic = format!("homeassistant/binary_sensor/nuxiva_{camera}_{label}/config");
    let body = json!({
        "name": format!("{clean} {label}"),
        "unique_id": format!("nuxiva_nvr_{camera}_{label}"),
        "state_topic": state,
        "payload_on": "on",
        "payload_off": "off",
        "device_class": "motion",
        "device": {"identifiers": [format!("nuxiva_nvr_{camera}")], "name": clean, "manufacturer": "Nuxiva"},
    });
    Some((topic, body.to_string()))
}
