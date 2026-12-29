use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const NODE_CRATES: [&str; 14] = [
    "solar-node",
    "solar-registry",
    "solar-pairing",
    "solar-router",
    "solar-people",
    "solar-audio",
    "solar-profiles",
    "solar-safety",
    "solar-standby",
    "solar-contract",
    "solar-hub",
    "solar-wire",
    "solar-integrations",
    "solar-syncnet",
];

const DEVICE_WORDS: [&str; 14] = [
    "esp32",
    "esp8266",
    "raspberry",
    "arduino",
    "android",
    "samsung",
    "xiaomi",
    "chromecast",
    "alexa",
    "nest",
    "philips",
    "tasmota",
    "sonoff",
    "roomba",
];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_sources(crate_name: &str) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let mut stack = vec![crates_dir().join(crate_name).join("src")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = fs::read_to_string(&path).expect("lettura");
                out.push((path, text));
            }
        }
    }
    out
}

fn production(sources: Vec<(PathBuf, String)>) -> Vec<(PathBuf, String)> {
    sources
        .into_iter()
        .filter(|(p, _)| {
            !p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("tests"))
        })
        .collect()
}

#[test]
fn core_crates_never_name_devices() {
    for name in NODE_CRATES {
        for (path, text) in production(rust_sources(name)) {
            let lower = text.to_lowercase();
            for word in DEVICE_WORDS {
                assert!(
                    !lower.contains(word),
                    "{} nomina il dispositivo {word}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn no_source_file_has_comments_or_exceeds_500_lines() {
    let mut checked = 0;
    for entry in fs::read_dir(crates_dir()).expect("crates").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        for (path, text) in rust_sources(&name) {
            checked += 1;
            assert!(
                text.lines().count() <= 500,
                "{} supera 500 righe",
                path.display()
            );
            for (number, line) in text.lines().enumerate() {
                let trimmed = line.trim_start();
                assert!(
                    !trimmed.starts_with("//") && !trimmed.starts_with("/*"),
                    "{}:{} contiene un commento",
                    path.display(),
                    number + 1
                );
            }
        }
    }
    assert!(checked > 50);
}

fn keys_in_sources() -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    let prefixes = [
        "solar.error.",
        "solar.route.",
        "solar.people.",
        "solar.quarantine.",
        "solar.policy.",
        "solar.profile.",
    ];
    for name in NODE_CRATES
        .iter()
        .filter(|n| **n != "solar-contract" && **n != "solar-hub")
    {
        for (_, text) in production(rust_sources(name)) {
            for part in text.split('"').skip(1).step_by(2) {
                let valid = part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_');
                if valid && prefixes.iter().any(|p| part.starts_with(p)) {
                    keys.insert(part.to_owned());
                }
            }
        }
    }
    keys
}

#[test]
fn every_message_key_is_translated_in_every_language() {
    let keys = keys_in_sources();
    assert!(keys.len() > 150);
    let reference: BTreeSet<String> = solar_node::catalog("it").expect("it").into_keys().collect();
    for locale in solar_node::LOCALES {
        let table = solar_node::catalog(locale).expect("catalogo");
        let present: BTreeSet<String> = table.keys().cloned().collect();
        assert_eq!(
            present, reference,
            "lingua {locale} diversa dal riferimento"
        );
        for key in &keys {
            assert!(table.contains_key(key), "manca {key} in {locale}");
        }
        assert!(table.values().all(|v| !v.trim().is_empty()));
    }
    assert_eq!(
        solar_node::translate("en", "solar.error.node.signature_invalid").expect("it"),
        "Invalid signature"
    );
    assert!(solar_node::translate("de", "x").is_err());
}

#[test]
fn brand_new_device_class_joins_with_zero_core_changes() {
    use solar_node::sim::{SimNode, SimSpec};
    use solar_node::{
        Budget, CapabilityId, Catalog, DataClass, ParamValue, Power, Preferences, Role,
        RoutingPolicy, Task, TaskKind,
    };
    use solar_registry::Registry;
    use solar_router::{Measure, MeasureKey, MeasurementReport, NodeView, Router};

    let node = SimNode::build(&SimSpec {
        seed: [42; 32],
        device_class: "forno-quantico".to_owned(),
        cpu_cores: 2,
        ram_kib: 2048,
        power: Power::Mains,
        roles: vec![Role::Compute],
        capabilities: vec![
            ("compute.cpu".to_owned(), Vec::<(String, ParamValue)>::new()),
            (
                "sensor.flusso_quantico".to_owned(),
                Vec::<(String, ParamValue)>::new(),
            ),
        ],
    })
    .expect("nodo");
    let mut registry = Registry::new(Catalog::builtin().expect("catalogo"));
    let id = registry
        .discover(node.manifest.clone(), 0)
        .expect("scoperta");
    let cpu = CapabilityId::parse("compute.cpu").expect("id");
    registry
        .approve(&id, std::slice::from_ref(&cpu), 1)
        .expect("approva");
    registry.scan_accepted(&id, 2).expect("scansione");
    let report = MeasurementReport::sign(
        &node.key,
        3,
        [
            (MeasureKey::CpuScore, 40),
            (MeasureKey::FreeMemMib, 1500),
            (MeasureKey::LatencyMs, 5),
        ]
        .into_iter()
        .map(|(k, v)| (k, Measure::exact(v)))
        .collect(),
    )
    .expect("misure");
    let record = registry.get(&id).expect("record");
    let view = NodeView::from_record(id, record, report, None, false);
    let task = Task {
        schema: "task/1".to_owned(),
        kind: TaskKind::Indexing,
        requires: vec![cpu],
        min_memory_mib: 100,
        max_latency_ms: 1000,
        data: DataClass::Personal,
        requester: "anna".to_owned(),
        budget: Budget {
            time_ms: 5000,
            energy_mj: 100,
            bytes: 1000,
        },
        prefer: Preferences {
            local_only: true,
            quality: 5,
            speed: 5,
        },
        near_zone: None,
    };
    let plan = Router::new(RoutingPolicy::default_policy())
        .route(&task, &[view])
        .expect("piano");
    assert_eq!(plan.chosen.node, id);
}
