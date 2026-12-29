use super::*;

fn provider(
    id: &str,
    locality: Locality,
    classes: &[TaskClass],
    needs: u32,
    cost: u64,
    pr: u8,
) -> Provider {
    Provider {
        id: ProviderId::parse(id).expect("id"),
        locality,
        classes: classes.to_vec(),
        needs_mb: needs,
        cost_per_call: cost,
        priority: pr,
    }
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(provider(
        "locale-piccolo",
        Locality::Local,
        &[TaskClass::Light],
        4000,
        0,
        1,
    ))
    .expect("r");
    r.register(provider(
        "locale-grande",
        Locality::Local,
        &[TaskClass::Reasoning, TaskClass::Light],
        12000,
        0,
        2,
    ))
    .expect("r");
    r.register(provider(
        "remoto",
        Locality::Remote,
        &[TaskClass::Reasoning, TaskClass::Light],
        0,
        10,
        9,
    ))
    .expect("r");
    r
}

const GPU_PC: HardwareProfile = HardwareProfile {
    ram_mb: 49152,
    gpu_vram_mb: 16384,
    cpu_threads: 16,
};
const CPU_SERVER: HardwareProfile = HardwareProfile {
    ram_mb: 8192,
    gpu_vram_mb: 0,
    cpu_threads: 4,
};

fn req(class: TaskClass, private: bool, remote: bool) -> Request {
    Request {
        class,
        private,
        allow_remote: remote,
    }
}

#[test]
fn light_tasks_prefer_local() {
    let d = route(
        &registry(),
        req(TaskClass::Light, false, true),
        GPU_PC,
        Budget::new(100),
    )
    .expect("d");
    assert_eq!(d.reason, Reason::LightRunsLocal);
    assert_eq!(d.provider.as_str(), "locale-grande");
    assert_eq!(d.unit, Some(ComputeUnit::Gpu));
}

#[test]
fn private_never_goes_remote() {
    let d = route(
        &registry(),
        req(TaskClass::Reasoning, true, true),
        CPU_SERVER,
        Budget::new(100),
    );
    assert!(d.is_err());
    let ok = route(
        &registry(),
        req(TaskClass::Reasoning, true, true),
        GPU_PC,
        Budget::new(100),
    )
    .expect("d");
    assert_eq!(ok.reason, Reason::PrivateStaysLocal);
    assert_eq!(ok.provider.as_str(), "locale-grande");
}

#[test]
fn cpu_server_runs_only_small_models() {
    let d = route(
        &registry(),
        req(TaskClass::Light, true, false),
        CPU_SERVER,
        Budget::new(0),
    )
    .expect("d");
    assert_eq!(d.provider.as_str(), "locale-piccolo");
    assert_eq!(d.unit, Some(ComputeUnit::Cpu));
}

#[test]
fn remote_requires_consent_and_budget() {
    let weak = HardwareProfile {
        ram_mb: 1024,
        gpu_vram_mb: 0,
        cpu_threads: 2,
    };
    assert!(
        route(
            &registry(),
            req(TaskClass::Reasoning, false, false),
            weak,
            Budget::new(100)
        )
        .is_err()
    );
    assert!(
        route(
            &registry(),
            req(TaskClass::Reasoning, false, true),
            weak,
            Budget::new(5)
        )
        .is_err()
    );
    let d = route(
        &registry(),
        req(TaskClass::Reasoning, false, true),
        weak,
        Budget::new(50),
    )
    .expect("d");
    assert_eq!(d.provider.as_str(), "remoto");
    assert_eq!(d.unit, None);
}

#[test]
fn budget_stops_spending() {
    let mut b = Budget::new(10);
    b.charge(7).expect("c");
    assert!(b.charge(7).is_err());
    assert_eq!(b.remaining(), 3);
}

#[test]
fn registry_rejects_duplicates_and_bad_ids() {
    let mut r = registry();
    assert!(
        r.register(provider("remoto", Locality::Remote, &[], 0, 0, 0))
            .is_err()
    );
    assert!(ProviderId::parse("Bad Id").is_err());
}
