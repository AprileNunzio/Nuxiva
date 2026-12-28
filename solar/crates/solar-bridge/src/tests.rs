use std::collections::BTreeMap;

use serde_json::json;
use solar_guard::Bridge;

use crate::*;

fn adapter(dir: &tempfile::TempDir) -> BridgeAdapter {
    BridgeAdapter::for_project(dir.path(), &BTreeMap::new()).expect("adapter")
}

#[test]
fn catalog_lists_known_apps() {
    let dir = tempfile::tempdir().expect("tmp");
    let catalog = adapter(&dir).catalog();
    let names: Vec<&str> = catalog["apps"]
        .as_array()
        .expect("apps")
        .iter()
        .filter_map(|a| a["app"].as_str())
        .collect();
    for expected in ["autocad", "archicad", "blender", "freecad"] {
        assert!(names.contains(&expected), "{expected}");
    }
}

#[test]
fn target_maps_app_and_operation() {
    let request = json!({
        "app": "autocad",
        "project": {"grant": "project", "path": "disegni"},
        "op": {"op": "probe"}
    });
    let target = target_of(&request).expect("target");
    assert_eq!(target.app, Bridge::Autocad);
    assert_eq!(target.operation, "probe");
}

#[test]
fn malformed_and_hostile_requests_are_rejected() {
    assert!(target_of(&json!({"app": "rm"})).is_err());
    assert!(target_of(&json!("x")).is_err());
    assert!(target_of(&json!({"app":"blender","project":{"grant":"project","path":"a"},"op":{"op":"probe"},"extra":1})).is_err());
    let dir = tempfile::tempdir().expect("tmp");
    let a = adapter(&dir);
    let escape = json!({"app":"blender","project":{"grant":"project","path":"../fuori"},"op":{"op":"create_project","name":"x"}});
    assert!(a.plan(&escape).is_err());
    let unknown_grant =
        json!({"app":"blender","project":{"grant":"home","path":"a"},"op":{"op":"probe"}});
    assert!(a.plan(&unknown_grant).is_err());
}

#[test]
fn run_without_a_configured_program_fails_closed() {
    let dir = tempfile::tempdir().expect("tmp");
    let request =
        json!({"app":"blender","project":{"grant":"project","path":"scena"},"op":{"op":"probe"}});
    assert!(adapter(&dir).run(&request).is_err());
}

#[test]
fn shells_cannot_be_registered_as_applications() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut apps = BTreeMap::new();
    apps.insert(
        "autocad".to_owned(),
        std::env::temp_dir().join("powershell.exe"),
    );
    assert!(BridgeAdapter::for_project(dir.path(), &apps).is_err());
}
