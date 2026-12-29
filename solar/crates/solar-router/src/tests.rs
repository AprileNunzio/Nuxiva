use std::collections::BTreeMap;

use ed25519_dalek::SigningKey;
use solar_domain::SolarError;
use solar_node::sim::{SimNode, SimSpec};
use solar_node::{
    Budget, CapabilityId, DataClass, ParamValue, Power, Preferences, Role, RoutingPolicy, SemVer,
    Task, TaskKind,
};

use super::*;

fn cap(id: &str) -> CapabilityId {
    CapabilityId::parse(id).expect("id")
}

struct Rig {
    key: SigningKey,
    id: solar_node::NodeId,
}

fn rig(seed: u8) -> Rig {
    let node = SimNode::build(&SimSpec {
        seed: [seed; 32],
        device_class: "pc".to_owned(),
        cpu_cores: 4,
        ram_kib: 1024,
        power: Power::Mains,
        roles: vec![Role::Compute],
        capabilities: Vec::<(String, Vec<(String, ParamValue)>)>::new(),
    })
    .expect("nodo");
    Rig {
        id: node.id(),
        key: node.key,
    }
}

fn measures(pairs: &[(MeasureKey, u32)]) -> BTreeMap<MeasureKey, Measure> {
    pairs
        .iter()
        .map(|(k, v)| (*k, Measure::exact(*v)))
        .collect()
}

fn view(rig: &Rig, pairs: &[(MeasureKey, u32)], caps: &[&str], zone: Option<&str>) -> NodeView {
    NodeView {
        id: rig.id,
        serving: true,
        approved: caps.iter().map(|c| cap(c)).collect(),
        report: MeasurementReport::sign(&rig.key, 0, measures(pairs)).expect("report"),
        zone: zone.map(str::to_owned),
        power: Power::Mains,
        remote: false,
        reliability: 100,
    }
}

fn gpu_pc(rig: &Rig) -> NodeView {
    view(
        rig,
        &[
            (MeasureKey::CpuScore, 80),
            (MeasureKey::FreeMemMib, 32_000),
            (MeasureKey::GpuScore, 85),
            (MeasureKey::GpuVramMib, 8_192),
            (MeasureKey::TokensPerSecond, 45),
            (MeasureKey::LatencyMs, 3),
            (MeasureKey::LoadPermille, 100),
            (MeasureKey::TempC, 55),
        ],
        &["compute.gpu", "compute.cpu", "llm.local", "speech.stt"],
        Some("studio"),
    )
}

fn cpu_server(rig: &Rig) -> NodeView {
    view(
        rig,
        &[
            (MeasureKey::CpuScore, 30),
            (MeasureKey::FreeMemMib, 8_000),
            (MeasureKey::LatencyMs, 4),
            (MeasureKey::LoadPermille, 50),
            (MeasureKey::TempC, 45),
        ],
        &["compute.cpu", "llm.local", "speech.stt"],
        Some("rack"),
    )
}

fn task(kind: TaskKind, data: DataClass, requires: &[&str]) -> Task {
    Task {
        schema: "task/1".to_owned(),
        kind,
        requires: requires.iter().map(|c| cap(c)).collect(),
        min_memory_mib: 512,
        max_latency_ms: 2_000,
        data,
        requester: "anna".to_owned(),
        budget: Budget {
            time_ms: 10_000,
            energy_mj: 1000,
            bytes: 1_000_000,
        },
        prefer: Preferences {
            local_only: false,
            quality: 5,
            speed: 5,
        },
        near_zone: None,
    }
}

fn router() -> Router {
    Router::new(RoutingPolicy::default_policy())
}

#[test]
fn gpu_pc_wins_reasoning_and_server_is_fallback() {
    let (a, b) = (rig(1), rig(2));
    let nodes = [cpu_server(&b), gpu_pc(&a)];
    let plan = router()
        .route(
            &task(TaskKind::Reasoning, DataClass::Personal, &["llm.local"]),
            &nodes,
        )
        .expect("piano");
    assert_eq!(plan.chosen.node, a.id);
    assert_eq!(plan.fallback.map(|c| c.node), Some(b.id));
    assert_eq!(
        plan.explanation.top_factors[0],
        "solar.route.factor.capability"
    );
}

#[test]
fn missing_gpu_capability_routes_to_cpu_node() {
    let (a, b) = (rig(1), rig(2));
    let nodes = [gpu_pc(&a), cpu_server(&b)];
    let plan = router()
        .route(
            &task(TaskKind::Indexing, DataClass::Public, &["llm.local"]),
            &nodes,
        )
        .expect("piano");
    assert!(plan.rejected.is_empty());
    let only_cpu = router()
        .route(
            &task(TaskKind::Indexing, DataClass::Public, &["compute.cpu"]),
            &[cpu_server(&b)],
        )
        .expect("piano");
    assert_eq!(only_cpu.chosen.node, b.id);
    assert!(only_cpu.fallback.is_none());
}

#[test]
fn hard_filters_reject_with_reason() {
    let (a, b) = (rig(1), rig(2));
    let mut offline = gpu_pc(&a);
    offline.serving = false;
    let nodes = [offline, cpu_server(&b)];
    let plan = router()
        .route(
            &task(TaskKind::Reasoning, DataClass::Public, &["llm.local"]),
            &nodes,
        )
        .expect("piano");
    assert_eq!(plan.rejected, vec![(a.id, Reject::NotServing)]);
    let mut heavy = task(TaskKind::Reasoning, DataClass::Public, &["llm.local"]);
    heavy.min_memory_mib = 100_000;
    assert!(router().route(&heavy, &nodes).is_err());
    let mut ungranted = task(TaskKind::Reasoning, DataClass::Public, &["actuator.lock"]);
    ungranted.min_memory_mib = 0;
    assert!(router().route(&ungranted, &nodes).is_err());
}

#[test]
fn minors_never_leave_the_local_network() {
    let (a, b) = (rig(1), rig(2));
    let mut cloud = gpu_pc(&a);
    cloud.remote = true;
    let local = cpu_server(&b);
    let plan = router()
        .route(
            &task(TaskKind::Reasoning, DataClass::Minor, &["llm.local"]),
            &[cloud.clone(), local.clone()],
        )
        .expect("piano");
    assert_eq!(plan.chosen.node, b.id);
    assert!(plan.rejected.contains(&(a.id, Reject::Privacy)));
    assert!(
        plan.explanation
            .rules
            .contains(&"solar.policy.minor_local".to_owned())
    );
    assert!(
        router()
            .route(
                &task(TaskKind::Reasoning, DataClass::Minor, &["llm.local"]),
                &[cloud]
            )
            .is_err()
    );
    let mut preferred = task(TaskKind::Reasoning, DataClass::Public, &["llm.local"]);
    preferred.prefer.local_only = true;
    let mut remote_only = gpu_pc(&a);
    remote_only.remote = true;
    assert!(router().route(&preferred, &[remote_only]).is_err());
}

#[test]
fn nearest_zone_wins_for_speech() {
    let (a, b) = (rig(1), rig(2));
    let mut kitchen = cpu_server(&a);
    kitchen.zone = Some("cucina".to_owned());
    let mut bedroom = cpu_server(&b);
    bedroom.zone = Some("camera".to_owned());
    let mut speech = task(TaskKind::Synthesis, DataClass::Personal, &["speech.stt"]);
    speech.near_zone = Some("camera".to_owned());
    let plan = router().route(&speech, &[kitchen, bedroom]).expect("piano");
    assert_eq!(plan.chosen.node, b.id);
}

#[test]
fn low_battery_nodes_are_skipped() {
    let a = rig(1);
    let mut phone = cpu_server(&a);
    phone.power = Power::Battery;
    phone.report = MeasurementReport::sign(
        &a.key,
        0,
        measures(&[
            (MeasureKey::CpuScore, 30),
            (MeasureKey::FreeMemMib, 8_000),
            (MeasureKey::LatencyMs, 4),
            (MeasureKey::BatteryPct, 10),
        ]),
    )
    .expect("report");
    let err = router().route(
        &task(TaskKind::Reasoning, DataClass::Public, &["llm.local"]),
        &[phone],
    );
    assert!(err.is_err());
}

#[test]
fn fallback_is_silent_unless_everything_fails() {
    let (a, b) = (rig(1), rig(2));
    let plan = router()
        .route(
            &task(TaskKind::Reasoning, DataClass::Public, &["llm.local"]),
            &[gpu_pc(&a), cpu_server(&b)],
        )
        .expect("piano");
    let (node, value, events) = run_plan(&plan, |id| {
        if id == a.id {
            Err(SolarError::limit("solar.error.timeout"))
        } else {
            Ok(7)
        }
    })
    .expect("ripiego");
    assert_eq!((node, value), (b.id, 7));
    assert_eq!(events.len(), 1);
    assert!(
        run_plan(&plan, |_| Err::<u8, _>(SolarError::limit(
            "solar.error.timeout"
        )))
        .is_err()
    );
}

#[test]
fn router_is_deterministic_and_replay_matches() {
    let (a, b) = (rig(1), rig(2));
    let nodes = vec![cpu_server(&b), gpu_pc(&a)];
    let t = task(TaskKind::Reasoning, DataClass::Personal, &["llm.local"]);
    let first = router().route(&t, &nodes).expect("piano");
    let second = router().route(&t, &nodes).expect("piano");
    assert_eq!(first, second);
    let log = vec![LoggedDecision {
        task: t,
        nodes,
        chosen: Some(first.chosen.node),
    }];
    assert!(replay(&RoutingPolicy::default_policy(), &log).is_empty());
    let drifted = vec![LoggedDecision {
        chosen: Some(b.id),
        ..log[0].clone()
    }];
    assert_eq!(replay(&RoutingPolicy::default_policy(), &drifted).len(), 1);
}

#[test]
fn estimator_pushes_slow_nodes_down() {
    let (a, b) = (rig(1), rig(2));
    let mut r = router();
    for _ in 0..20 {
        r.observe(a.id, TaskKind::Indexing, 9_500);
        r.observe(b.id, TaskKind::Indexing, 500);
    }
    let mut twin_a = cpu_server(&a);
    let mut twin_b = cpu_server(&b);
    twin_a.zone = None;
    twin_b.zone = None;
    let plan = r
        .route(
            &task(TaskKind::Indexing, DataClass::Public, &["compute.cpu"]),
            &[twin_a, twin_b],
        )
        .expect("piano");
    assert_eq!(plan.chosen.node, b.id);
}

#[test]
fn reports_are_signed_and_bounds_checked() {
    let a = rig(1);
    let report = MeasurementReport::sign(&a.key, 5, measures(&[(MeasureKey::CpuScore, 10)]))
        .expect("report");
    assert!(report.verify(&a.key.verifying_key()).is_ok());
    let mut forged = report.clone();
    forged.at_ms = 6;
    assert!(forged.verify(&a.key.verifying_key()).is_err());
    let bad = BTreeMap::from([(
        MeasureKey::CpuScore,
        Measure {
            value: 5,
            low: 9,
            high: 10,
        },
    )]);
    assert!(MeasurementReport::sign(&a.key, 0, bad).is_err());
    let other = rig(2);
    assert!(report.verify(&other.key.verifying_key()).is_err());
}

#[test]
fn levels_follow_measures() {
    let (a, b) = (rig(1), rig(2));
    assert_eq!(level_for(&gpu_pc(&a).report, Domain::Language), Level::L4);
    assert_eq!(
        level_for(&cpu_server(&b).report, Domain::Language),
        Level::L2
    );
    assert_eq!(level_for(&cpu_server(&b).report, Domain::Vision), Level::L2);
    assert!(Level::L4 > Level::L3);
}

fn entry(id: &str, local: bool, memory: u32, quality: u8) -> ModelEntry {
    ModelEntry {
        id: id.to_owned(),
        local,
        memory_mib: memory,
        context: 32_000,
        vision: false,
        tools: true,
        languages: vec!["it".to_owned(), "en".to_owned()],
        quality,
        cost_milli: 0,
    }
}

fn needs(data: DataClass, allow_remote: bool) -> ModelNeeds {
    ModelNeeds {
        vision: false,
        tools: true,
        language: "it".to_owned(),
        min_context: 8_000,
        allow_remote,
        data,
    }
}

#[test]
fn model_router_respects_memory_privacy_and_budget() {
    let (a, b) = (rig(1), rig(2));
    let mut registry = ModelRegistry::new();
    registry
        .register(entry("small", true, 2_000, 60))
        .expect("m");
    registry.register(entry("big", true, 7_000, 90)).expect("m");
    registry.register(entry("cloud", false, 0, 99)).expect("m");
    assert!(registry.register(entry("small", true, 1, 1)).is_err());
    registry.record_speed(a.id, "big", 40);
    let on_gpu = registry.choose(&needs(DataClass::Personal, false), &gpu_pc(&a));
    assert_eq!(on_gpu.first().map(|c| c.model.as_str()), Some("big"));
    assert!(on_gpu.iter().all(|c| c.model != "cloud"));
    let on_cpu = registry.choose(&needs(DataClass::Personal, false), &cpu_server(&b));
    assert!(on_cpu.iter().any(|c| c.model == "big"));
    let tiny = view(&b, &[(MeasureKey::FreeMemMib, 3_000)], &[], None);
    let small_only = registry.choose(&needs(DataClass::Personal, false), &tiny);
    assert_eq!(small_only.len(), 1);
    let remote_ok = registry.choose(&needs(DataClass::Public, true), &gpu_pc(&a));
    assert_eq!(remote_ok.first().map(|c| c.model.as_str()), Some("cloud"));
    let minor = registry.choose(&needs(DataClass::Minor, true), &gpu_pc(&a));
    assert!(minor.iter().all(|c| c.model != "cloud"));
    let mut spend = SpendLimit::new(100);
    assert!(spend.charge(60).is_ok());
    assert!(spend.charge(60).is_err());
    spend.reset();
    assert!(spend.charge(100).is_ok());
}

#[test]
fn driver_installation_requires_approval_hash_and_restore_point() {
    let authority = SigningKey::from_bytes(&[9; 32]);
    let package = b"driver-package";
    let hash = *blake3::hash(package).as_bytes();
    let offer = DriverOffer::sign(
        &authority,
        "gpu-runtime",
        SemVer::new(1, 4, 0),
        "downloads.example.org",
        hash,
    );
    let key = authority.verifying_key();
    assert!(DriverProposal::propose(offer.clone(), &key, &["other.example.org"]).is_err());
    let rogue = SigningKey::from_bytes(&[1; 32]);
    assert!(
        DriverProposal::propose(
            offer.clone(),
            &rogue.verifying_key(),
            &["downloads.example.org"]
        )
        .is_err()
    );
    let mut proposal =
        DriverProposal::propose(offer, &key, &["downloads.example.org"]).expect("proposta");
    assert!(proposal.begin_install("rp-1", package).is_err());
    proposal.approve("anna").expect("approvazione");
    assert!(proposal.begin_install("", package).is_err());
    assert!(proposal.begin_install("rp-1", b"tampered").is_err());
    proposal
        .begin_install("rp-1", package)
        .expect("installazione");
    proposal.complete().expect("completa");
    assert_eq!(proposal.state(), ProposalState::Installed);
    assert_eq!(proposal.rollback().expect("ripristino"), "rp-1");
    assert_eq!(proposal.state(), ProposalState::RolledBack);
    assert!(proposal.audit().len() >= 5);
}
