use serde_json::json;
use solar_contract::{Capability, CapabilitySet, ContractVersion, ContractWindow, PluginId};
use solar_events::EventBus;

use super::*;

fn registry(granted: CapabilitySet, min: u16, max: u16) -> (PluginRegistry, EventBus) {
    let bus = EventBus::new();
    let window = ContractWindow::new(ContractVersion::new(min, 0), ContractVersion::new(max, 9))
        .expect("finestra");
    (
        PluginRegistry::new(RegistryPolicy { window, granted }, bus.clone()),
        bus,
    )
}

fn read_only() -> CapabilitySet {
    CapabilitySet::empty().with(Capability::ReadProject)
}

#[test]
fn example_plugin_installs_and_runs_without_touching_core() {
    let (mut reg, bus) = registry(read_only(), 1, 1);
    let sub = bus.subscribe("solar.plugin").expect("sub");
    reg.install(Box::new(EchoPlugin::new().expect("plugin")), 1)
        .expect("install");
    assert!(sub.try_next().is_some());
    let id = PluginId::parse("echo-demo").expect("id");
    let out = reg.call(&id, "echo", &json!({"x": 1})).expect("call");
    assert_eq!(out, json!({"x": 1}));
}

#[test]
fn rejects_plugin_outside_contract_window() {
    let (mut reg, _) = registry(read_only(), 2, 2);
    assert!(
        reg.install(Box::new(EchoPlugin::new().expect("plugin")), 1)
            .is_err()
    );
}

#[test]
fn rejects_ungranted_capabilities() {
    let (mut reg, _) = registry(CapabilitySet::empty(), 1, 1);
    let error = reg
        .install(Box::new(EchoPlugin::new().expect("plugin")), 1)
        .expect_err("negato");
    assert_eq!(error.key(), "solar.error.plugin.capability_denied");
}

#[test]
fn rejects_duplicates_unknown_tools_and_oversize_input() {
    let (mut reg, _) = registry(read_only(), 1, 1);
    reg.install(Box::new(EchoPlugin::new().expect("plugin")), 1)
        .expect("install");
    assert!(
        reg.install(Box::new(EchoPlugin::new().expect("plugin")), 2)
            .is_err()
    );
    let id = PluginId::parse("echo-demo").expect("id");
    assert!(reg.call(&id, "missing", &json!({})).is_err());
    let big = json!("x".repeat(MAX_INPUT_BYTES + 1));
    assert!(reg.call(&id, "echo", &big).is_err());
    reg.remove(&id).expect("remove");
    assert!(reg.call(&id, "echo", &json!({})).is_err());
}

#[test]
fn example_passes_contract_suite() {
    verify_contract(&EchoPlugin::new().expect("plugin")).expect("conforme");
}
