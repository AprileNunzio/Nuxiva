use crate::*;

fn sheet(cpu_rate: u32, gpu: Option<GpuProbe>, mem_mb: u64) -> HardwareSheet {
    HardwareSheet {
        cpu_cores: 4,
        mem_mb,
        cpu_infer_per_s: cpu_rate,
        gpu,
        disk_write_mbps: 200,
        disk_free_mb: 500_000,
        on_battery: false,
    }
}

fn cam(id: &str, priority: Priority, sub: bool) -> CameraDecl {
    CameraDecl {
        id: id.to_owned(),
        priority,
        main_kbps: 4_000,
        sub_stream: sub,
    }
}

#[test]
fn low_memory_falls_back_to_record_only() {
    let p = calibrate(
        &sheet(100, None, 1024),
        &[cam("a", Priority::Entrance, true)],
        Mode::Balanced,
    )
    .unwrap_or_else(|_| unreachable!());
    assert_eq!(p.analyzed, 0);
    assert!(p.plans.iter().all(|c| c.record && !c.analysis));
}

#[test]
fn entrance_gets_ai_before_interior_when_capacity_is_short() {
    let cams = [
        cam("zz", Priority::Interior, true),
        cam("aa", Priority::Entrance, true),
        cam("mm", Priority::Perimeter, true),
    ];
    let p = calibrate(&sheet(2, None, 8192), &cams, Mode::Saver).unwrap_or_else(|_| unreachable!());
    let by = |id: &str| p.plans.iter().find(|c| c.id == id).map(|c| c.analysis);
    assert_eq!(by("aa"), Some(true));
    assert_eq!(by("zz"), Some(false));
    assert!(p.plans.iter().all(|c| c.record));
    assert!(p.warnings.iter().any(|w| w == "capacity_exhausted"));
}

#[test]
fn gpu_selects_heavy_model() {
    let gpu = Some(GpuProbe {
        infer_per_s: 400,
        decode_streams: 16,
    });
    let p = calibrate(
        &sheet(10, gpu, 16384),
        &[cam("a", Priority::Entrance, true)],
        Mode::Accuracy,
    )
    .unwrap_or_else(|_| unreachable!());
    assert_eq!(
        p.plans.first().map(|c| (c.provider, c.model)),
        Some((Provider::Gpu, ModelClass::Heavy))
    );
}

#[test]
fn camera_without_substream_is_not_analyzed() {
    let p = calibrate(
        &sheet(100, None, 8192),
        &[cam("a", Priority::Entrance, false)],
        Mode::Balanced,
    )
    .unwrap_or_else(|_| unreachable!());
    assert_eq!(
        p.plans.first().map(|c| c.reason.as_str()),
        Some("no_sub_stream")
    );
}

#[test]
fn battery_reduces_budget_and_warns() {
    let mut s = sheet(10, None, 8192);
    s.on_battery = true;
    let p = calibrate(&s, &[cam("a", Priority::Entrance, true)], Mode::Accuracy)
        .unwrap_or_else(|_| unreachable!());
    assert!(p.warnings.iter().any(|w| w == "on_battery"));
}

#[test]
fn invalid_input_is_rejected() {
    let bad = [cam("../x", Priority::Entrance, true)];
    assert_eq!(
        calibrate(&sheet(10, None, 8192), &bad, Mode::Balanced),
        Err(CalibrateError::InvalidId)
    );
    let mut s = sheet(10, None, 8192);
    s.cpu_cores = 0;
    assert_eq!(
        calibrate(&s, &[], Mode::Balanced),
        Err(CalibrateError::InvalidSheet)
    );
}

#[test]
fn slow_disk_warns_but_keeps_recording() {
    let mut s = sheet(100, None, 8192);
    s.disk_write_mbps = 0;
    let p = calibrate(&s, &[cam("a", Priority::Entrance, true)], Mode::Balanced)
        .unwrap_or_else(|_| unreachable!());
    assert!(p.warnings.iter().any(|w| w == "disk_write_low"));
    assert!(p.plans.iter().all(|c| c.record));
}

#[test]
fn controller_uses_hysteresis() {
    let mut c = Controller::new();
    let hot = Load {
        queue_depth: 20,
        latency_ms: 100,
        dropped: 0,
    };
    assert_eq!(c.observe(hot), Step::Hold);
    assert_eq!(c.observe(hot), Step::Hold);
    assert_eq!(c.observe(hot), Step::Down);
    let calm = Load {
        queue_depth: 0,
        latency_ms: 50,
        dropped: 0,
    };
    let ups = (0..30).filter(|_| c.observe(calm) == Step::Up).count();
    assert_eq!(ups, 1);
}

#[test]
fn deterministic_order() {
    let cams = [
        cam("b", Priority::Perimeter, true),
        cam("a", Priority::Perimeter, true),
    ];
    let one =
        calibrate(&sheet(50, None, 8192), &cams, Mode::Balanced).unwrap_or_else(|_| unreachable!());
    let two =
        calibrate(&sheet(50, None, 8192), &cams, Mode::Balanced).unwrap_or_else(|_| unreachable!());
    assert_eq!(one, two);
}
