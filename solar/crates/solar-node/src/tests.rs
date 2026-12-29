use super::sim::{SimNode, SimSpec};
use super::*;

fn spec(seed: u8, caps: Vec<(&str, Vec<(&str, ParamValue)>)>) -> SimSpec {
    SimSpec {
        seed: [seed; 32],
        device_class: "mcu".to_owned(),
        cpu_cores: 1,
        ram_kib: 320,
        power: Power::Mains,
        roles: vec![Role::Sensor],
        capabilities: caps
            .into_iter()
            .map(|(id, params)| {
                (
                    id.to_owned(),
                    params.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
                )
            })
            .collect(),
    }
}

#[test]
fn builtin_catalog_loads() {
    let catalog = Catalog::builtin().expect("catalogo");
    assert!(catalog.len() >= 30);
    assert!(
        catalog
            .get(&CapabilityId::parse("audio.capture").expect("id"))
            .is_some()
    );
}

#[test]
fn manifest_roundtrip_and_signature() {
    let node = SimNode::build(&spec(7, vec![("sensor.temperature", vec![])])).expect("nodo");
    let json = node.manifest.to_json().expect("json");
    let parsed = NodeManifest::parse(&json).expect("parse");
    parsed.verify_signature().expect("firma");
    assert_eq!(parsed.body, node.manifest.body);
}

#[test]
fn tampered_manifest_fails_signature() {
    let node = SimNode::build(&spec(7, vec![("sensor.temperature", vec![])])).expect("nodo");
    let json = String::from_utf8(node.manifest.to_json().expect("json")).expect("utf8");
    let altered = json.replace("\"mcu\"", "\"tv\"");
    let parsed = NodeManifest::parse(altered.as_bytes()).expect("parse");
    assert!(parsed.verify_signature().is_err());
}

#[test]
fn node_id_must_match_key() {
    let node = SimNode::build(&spec(7, vec![])).expect("nodo");
    let other = SimNode::build(&spec(8, vec![])).expect("altro");
    let json = String::from_utf8(node.manifest.to_json().expect("json")).expect("utf8");
    let forged = json.replace(&node.id().to_hex(), &other.id().to_hex());
    assert!(NodeManifest::parse(forged.as_bytes()).is_err());
}

#[test]
fn unknown_fields_are_kept_aside() {
    let node = SimNode::build(&spec(9, vec![])).expect("nodo");
    let json = String::from_utf8(node.manifest.to_json().expect("json")).expect("utf8");
    let extended = json.replacen('{', "{\"future\":1,", 1);
    let parsed = NodeManifest::parse(extended.as_bytes()).expect("parse");
    assert_eq!(parsed.ignored_fields, vec!["future".to_owned()]);
    parsed.verify_signature().expect("firma");
}

#[test]
fn missing_signature_and_oversize_rejected() {
    assert!(NodeManifest::parse(b"{}").is_err());
    assert!(NodeManifest::parse(&vec![b' '; MAX_MANIFEST_BYTES + 1]).is_err());
}

#[test]
fn invented_capability_is_unknown_not_fatal() {
    let node = SimNode::build(&spec(
        3,
        vec![
            ("sensor.temperature", vec![]),
            ("sensor.quantum_flux", vec![]),
        ],
    ))
    .expect("nodo");
    let report = node
        .manifest
        .validate_capabilities(&Catalog::builtin().expect("catalogo"))
        .expect("report");
    assert_eq!(report.accepted.len(), 1);
    assert_eq!(report.unknown.len(), 1);
}

#[test]
fn param_range_and_type_enforced() {
    let catalog = Catalog::builtin().expect("catalogo");
    let bad = SimNode::build(&spec(
        4,
        vec![("audio.capture", vec![("channels", ParamValue::Int(999))])],
    ))
    .expect("nodo");
    assert!(bad.manifest.validate_capabilities(&catalog).is_err());
    let wrong = SimNode::build(&spec(
        4,
        vec![("audio.capture", vec![("channels", ParamValue::Bool(true))])],
    ))
    .expect("nodo");
    assert!(wrong.manifest.validate_capabilities(&catalog).is_err());
    let ghost = SimNode::build(&spec(
        4,
        vec![("audio.capture", vec![("nope", ParamValue::Int(1))])],
    ))
    .expect("nodo");
    assert!(ghost.manifest.validate_capabilities(&catalog).is_err());
}

#[test]
fn sensitive_capabilities_are_flagged() {
    let node = SimNode::build(&spec(
        5,
        vec![
            ("audio.capture", vec![]),
            ("sensor.light", vec![]),
            ("actuator.lock", vec![]),
        ],
    ))
    .expect("nodo");
    let report = node
        .manifest
        .validate_capabilities(&Catalog::builtin().expect("catalogo"))
        .expect("report");
    assert_eq!(report.sensitive().len(), 2);
}

#[test]
fn duplicate_capabilities_rejected() {
    let node = SimNode::build(&spec(
        6,
        vec![("sensor.light", vec![]), ("sensor.light", vec![])],
    ))
    .expect("nodo");
    let json = node.manifest.to_json().expect("json");
    assert!(NodeManifest::parse(&json).is_err());
}

#[test]
fn capability_ids_are_validated() {
    for bad in ["", "A.b", "a..b", "a.b-c", ".a", "x".repeat(60).as_str()] {
        assert!(CapabilityId::parse(bad).is_err());
    }
}

fn envelope() -> Envelope {
    let a = SimNode::build(&spec(1, vec![])).expect("a");
    let b = SimNode::build(&spec(2, vec![])).expect("b");
    Envelope {
        major: 1,
        id: 10,
        correlation: Some(9),
        from: a.id(),
        to: b.id(),
        expires_ms: 5_000,
        counter: 3,
        class: DataClass::Personal,
        kind: MessageKind::Heartbeat,
        body: [
            ("load".to_owned(), ParamValue::Int(12)),
            ("ok".to_owned(), ParamValue::Bool(true)),
            ("note".to_owned(), ParamValue::Text("x".to_owned())),
        ]
        .into_iter()
        .collect(),
    }
}

#[test]
fn json_and_cbor_encode_the_same_message() {
    let message = envelope();
    let from_json = Envelope::from_json(&message.to_json().expect("json")).expect("dec json");
    let from_cbor = Envelope::from_cbor(&message.to_cbor().expect("cbor")).expect("dec cbor");
    assert_eq!(from_json, message);
    assert_eq!(from_cbor, message);
    assert!(message.to_cbor().expect("cbor").len() < message.to_json().expect("json").len());
}

#[test]
fn envelope_rules() {
    let mut message = envelope();
    assert!(message.validate(1_000).is_ok());
    assert!(message.validate(5_000).is_err());
    message.major = 2;
    assert!(message.validate(1_000).is_err());
    assert!(Envelope::from_cbor(&vec![0; MAX_ENVELOPE_BYTES + 1]).is_err());
    assert!(Envelope::from_cbor(&[0xff, 0x00]).is_err());
}

#[test]
fn version_negotiation() {
    let ours = ProtocolWindow { min: 1, max: 3 };
    assert_eq!(ours.negotiate(ProtocolWindow { min: 2, max: 5 }), Ok(3));
    assert_eq!(ours.negotiate(ProtocolWindow { min: 1, max: 1 }), Ok(1));
    assert_eq!(
        ours.negotiate(ProtocolWindow { min: 4, max: 5 }),
        Err(VersionRefusal { window: ours })
    );
}

#[test]
fn task_probe_policy_parsing() {
    let task = br#"{"schema":"task/1","kind":"transcription","requires":["speech.stt"],"min_memory_mib":512,"max_latency_ms":2000,"data":"minor","requester":"anna","budget":{"time_ms":5000,"energy_mj":100,"bytes":1000},"prefer":{"local_only":true,"quality":5,"speed":5}}"#;
    assert!(Task::parse(task).is_ok());
    let bad = String::from_utf8_lossy(task).replace("\"quality\":5", "\"quality\":50");
    assert!(Task::parse(bad.as_bytes()).is_err());
    let probe = br#"{"schema":"probe/1","id":"cpu.bench","kind":"cpu_bench","budget":{"time_ms":500,"energy_mj":10,"bytes":0}}"#;
    let definition = ProbeDefinition::parse(probe).expect("probe");
    let request = ProbeRequest {
        definition: definition.clone(),
        consent: false,
    };
    assert!(request.authorize(&[ProbeKind::CpuBench], true).is_ok());
    assert!(request.authorize(&[], true).is_err());
    assert!(request.authorize(&[ProbeKind::CpuBench], false).is_err());
    let actuator = ProbeRequest {
        definition: ProbeDefinition {
            kind: ProbeKind::ActuatorSelfTest,
            ..definition
        },
        consent: false,
    };
    assert!(
        actuator
            .authorize(&[ProbeKind::ActuatorSelfTest], true)
            .is_err()
    );
}

#[test]
fn default_policy_is_valid_and_locks_minors() {
    let policy = RoutingPolicy::default_policy();
    let bytes = serde_json::to_vec(&policy).expect("json");
    assert_eq!(RoutingPolicy::parse(&bytes).expect("parse"), policy);
    assert!(
        policy
            .actions_for(DataClass::Minor, TaskKind::Reasoning)
            .contains(&Action::LocalOnly)
    );
    assert!(
        !policy
            .actions_for(DataClass::Public, TaskKind::Reasoning)
            .contains(&Action::LocalOnly)
    );
}

#[test]
fn signing_is_domain_separated() {
    let key = ed25519_dalek::SigningKey::from_bytes(&[1; 32]);
    let signature = signing::sign("a", &key, b"data");
    assert!(signing::verify("a", &key.verifying_key(), b"data", &signature).is_ok());
    assert!(signing::verify("b", &key.verifying_key(), b"data", &signature).is_err());
    assert!(signing::verify("a", &key.verifying_key(), b"datb", &signature).is_err());
}
