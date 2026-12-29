use ed25519_dalek::SigningKey;
use solar_node::sim::{SimNode, SimSpec};
use solar_node::{CapabilityId, Catalog, ParamValue, Power, Role};

use super::*;

fn node(seed: u8, caps: &[&str]) -> SimNode {
    SimNode::build(&SimSpec {
        seed: [seed; 32],
        device_class: "sbc".to_owned(),
        cpu_cores: 4,
        ram_kib: 1_000_000,
        power: Power::Mains,
        roles: vec![Role::Sensor],
        capabilities: caps
            .iter()
            .map(|c| ((*c).to_owned(), Vec::<(String, ParamValue)>::new()))
            .collect(),
    })
    .expect("nodo")
}

fn registry() -> Registry {
    Registry::new(Catalog::builtin().expect("catalogo"))
}

fn cap(id: &str) -> CapabilityId {
    CapabilityId::parse(id).expect("id")
}

#[test]
fn ten_simulated_nodes_register_as_pending_without_permissions() {
    let mut registry = registry();
    for seed in 1..=10 {
        let n = node(seed, &["sensor.light", "audio.capture"]);
        let id = registry
            .discover(n.manifest.clone(), 1_000)
            .expect("scoperta");
        assert_eq!(registry.get(&id).expect("record").state, NodeState::Pending);
        assert!(!registry.permits(&id, &cap("sensor.light")));
    }
    assert_eq!(registry.len(), 10);
    assert_eq!(registry.take_changes().len(), 10);
    registry.audit().verify().expect("audit");
}

#[test]
fn approval_scan_and_permissions() {
    let mut registry = registry();
    let n = node(1, &["sensor.light", "audio.capture"]);
    let id = registry.discover(n.manifest.clone(), 0).expect("scoperta");
    assert!(registry.scan_accepted(&id, 1).is_err());
    assert!(registry.approve(&id, &[cap("actuator.lock")], 1).is_err());
    registry
        .approve(&id, &[cap("sensor.light")], 2)
        .expect("approva");
    assert!(!registry.permits(&id, &cap("sensor.light")));
    registry.scan_accepted(&id, 3).expect("scansione");
    assert!(registry.permits(&id, &cap("sensor.light")));
    assert!(!registry.permits(&id, &cap("audio.capture")));
}

#[test]
fn tampered_manifest_is_refused() {
    let mut registry = registry();
    let n = node(1, &["sensor.light"]);
    let json = String::from_utf8(n.manifest.to_json().expect("json")).expect("utf8");
    let forged =
        solar_node::NodeManifest::parse(json.replace("sbc", "pc").as_bytes()).expect("parse");
    assert!(registry.discover(forged, 0).is_err());
    assert!(registry.is_empty());
}

#[test]
fn offline_online_and_expiry() {
    let mut registry = registry();
    let id = registry
        .discover(node(1, &["sensor.light"]).manifest, 0)
        .expect("scoperta");
    registry
        .approve(&id, &[cap("sensor.light")], 1)
        .expect("approva");
    registry.scan_accepted(&id, 2).expect("scan");
    assert_eq!(registry.expire(100_000, 30_000).expect("expire"), vec![id]);
    assert_eq!(registry.get(&id).expect("r").state, NodeState::Offline);
    assert!(!registry.permits(&id, &cap("sensor.light")));
    registry.heartbeat(&id, 100_500).expect("hb");
    assert_eq!(registry.get(&id).expect("r").state, NodeState::Online);
}

#[test]
fn quarantine_release_requires_new_approval() {
    let mut registry = registry();
    let id = registry
        .discover(node(1, &["sensor.light"]).manifest, 0)
        .expect("scoperta");
    registry
        .approve(&id, &[cap("sensor.light")], 1)
        .expect("approva");
    registry.scan_accepted(&id, 2).expect("scan");
    registry.quarantine(&id, 3).expect("quarantena");
    assert!(registry.heartbeat(&id, 4).is_ok());
    assert_eq!(registry.get(&id).expect("r").state, NodeState::Quarantined);
    registry.release(&id, 5).expect("rilascio");
    assert!(!registry.permits(&id, &cap("sensor.light")));
    assert_eq!(registry.get(&id).expect("r").state, NodeState::Pending);
}

#[test]
fn revoked_nodes_never_return() {
    let mut registry = registry();
    let n = node(1, &["sensor.light"]);
    let id = registry.discover(n.manifest.clone(), 0).expect("scoperta");
    registry.revoke(&id, 1).expect("revoca");
    assert!(registry.discover(n.manifest, 2).is_err());
    assert!(registry.approve(&id, &[], 3).is_err());
    assert!(registry.release(&id, 4).is_err());
    registry.audit().verify().expect("audit");
}

#[test]
fn widening_sensitive_capabilities_needs_new_approval() {
    let mut registry = registry();
    let base = node(1, &["sensor.light"]);
    let id = registry.discover(base.manifest, 0).expect("scoperta");
    registry
        .approve(&id, &[cap("sensor.light")], 1)
        .expect("approva");
    registry.scan_accepted(&id, 2).expect("scan");
    let quiet = node(1, &["sensor.light", "sensor.humidity"]);
    registry.discover(quiet.manifest, 3).expect("aggiornamento");
    assert_eq!(registry.get(&id).expect("r").state, NodeState::Online);
    let loud = node(1, &["sensor.light", "audio.capture"]);
    registry.discover(loud.manifest, 4).expect("aggiornamento");
    assert_eq!(registry.get(&id).expect("r").state, NodeState::Pending);
}

#[test]
fn discovery_filter_rules() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let mut filter = DiscoveryFilter::new(&["lan0"], 1_000, 3);
    let first = Announce::create(&key, 1, "lan0", 1);
    assert!(filter.accept(&first, 0).is_ok());
    assert!(filter.accept(&first, 10).is_err());
    assert!(
        filter
            .accept(&Announce::create(&key, 1, "wan0", 2), 20)
            .is_err()
    );
    assert!(
        filter
            .accept(&Announce::create(&key, 9, "lan0", 3), 30)
            .is_err()
    );
    let mut forged = Announce::create(&key, 1, "lan0", 4);
    forged.seq = 5;
    assert!(filter.accept(&forged, 40).is_err());
    assert!(filter.rejected() >= 4);
}

#[test]
fn discovery_rate_limit_resets_per_window() {
    let key = SigningKey::from_bytes(&[6; 32]);
    let mut filter = DiscoveryFilter::new(&["lan0"], 1_000, 2);
    assert!(
        filter
            .accept(&Announce::create(&key, 1, "lan0", 1), 0)
            .is_ok()
    );
    assert!(
        filter
            .accept(&Announce::create(&key, 1, "lan0", 2), 1)
            .is_ok()
    );
    assert!(
        filter
            .accept(&Announce::create(&key, 1, "lan0", 3), 2)
            .is_err()
    );
    assert!(
        filter
            .accept(&Announce::create(&key, 1, "lan0", 4), 1_500)
            .is_ok()
    );
}

#[test]
fn anomaly_monitor_flags_abuse() {
    let thresholds = Thresholds {
        window_ms: 1_000,
        max_messages: 3,
        max_bad_signatures: 1,
        max_skew_ms: 5_000,
    };
    let mut monitor = AnomalyMonitor::new(thresholds, 0);
    for _ in 0..3 {
        assert!(monitor.observe(Observation::Message, 1).is_none());
    }
    assert_eq!(
        monitor.observe(Observation::Message, 2),
        Some(Reason::Flood)
    );
    assert!(monitor.observe(Observation::Message, 2_000).is_none());
    assert!(monitor.observe(Observation::BadSignature, 2_001).is_none());
    assert_eq!(
        monitor.observe(Observation::BadSignature, 2_002),
        Some(Reason::RepeatedBadSignature)
    );
    assert_eq!(
        monitor.observe(Observation::UndeclaredCapability, 2_003),
        Some(Reason::UndeclaredCapability)
    );
    assert_eq!(
        monitor.observe(Observation::ClockSkewMs(60_000), 2_004),
        Some(Reason::ClockIncoherent)
    );
}

#[test]
fn state_machine_forbids_shortcuts() {
    assert!(!NodeState::Pending.can_move_to(NodeState::Online));
    assert!(!NodeState::Quarantined.can_move_to(NodeState::Online));
    assert!(NodeState::Online.can_move_to(NodeState::Revoked));
    assert!(!NodeState::Revoked.can_move_to(NodeState::Pending));
}

#[test]
fn summary_json_lists_nodes_with_state() {
    let mut registry = registry();
    let id = registry
        .discover(node(1, &["sensor.light"]).manifest, 0)
        .expect("scoperta");
    let value: serde_json::Value = serde_json::from_str(&registry.summary_json()).expect("json");
    assert_eq!(value["nodes"][0]["id"], id.to_hex());
    assert_eq!(value["nodes"][0]["state"], "pending");
}
