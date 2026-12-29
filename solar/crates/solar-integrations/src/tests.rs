use solar_node::{CapabilityId, ProbeKind};

use super::*;

#[test]
fn barge_in_cancels_speech_and_conversation_window_closes() {
    let mut s = Session::new(5_000);
    assert_eq!(s.on(Event::WakeWord, 0), Action::StartCapture);
    assert_eq!(s.on(Event::SpeechEnded, 1_000), Action::None);
    assert_eq!(s.on(Event::ResponseReady, 1_500), Action::StartSynthesis);
    assert_eq!(s.on(Event::SpeechStarted, 2_000), Action::CancelSynthesis);
    assert_eq!(s.phase(), Phase::Listening);
    s.on(Event::SpeechEnded, 3_000);
    s.on(Event::ResponseReady, 3_500);
    s.on(Event::ResponseDone, 6_000);
    assert_eq!(s.phase(), Phase::FollowUp);
    assert_eq!(s.on(Event::Tick, 8_000), Action::None);
    assert_eq!(s.on(Event::SpeechStarted, 9_000), Action::StartCapture);
    s.on(Event::SpeechEnded, 9_500);
    s.on(Event::ResponseReady, 9_600);
    s.on(Event::ResponseDone, 10_000);
    assert_eq!(s.on(Event::Tick, 16_000), Action::CloseWindow);
    assert_eq!(s.phase(), Phase::Idle);
    assert_eq!(s.on(Event::SpeechStarted, 17_000), Action::None);
}

#[test]
fn quick_commands_and_latency_budget() {
    assert_eq!(quick_command(" Sì! "), Some(QuickCommand::Yes));
    assert_eq!(quick_command("aspetta"), Some(QuickCommand::Wait));
    assert_eq!(quick_command("Continue."), Some(QuickCommand::Continue));
    assert_eq!(quick_command("apri la porta"), None);
    assert!(latency_within_budget(700, true));
    assert!(!latency_within_budget(900, true));
    assert!(latency_within_budget(1_400, false));
}

#[test]
fn entities_map_to_capabilities_through_data() {
    let map = EntityMap::parse(br#"{"domains":{"light":"actuator.dimmer","switch":"actuator.relay","sensor":"sensor.temperature"}}"#).expect("mappa");
    assert_eq!(
        map.capability_for("light.cucina").map(CapabilityId::as_str),
        Some("actuator.dimmer")
    );
    assert!(map.capability_for("vacuum.salotto").is_none());
    assert!(map.capability_for("nodomain").is_none());
    assert!(EntityMap::parse(br#"{"domains":{"x":"Bad Cap"}}"#).is_err());
    assert!(EntityMap::parse(br#"{"extra":1}"#).is_err());
}

#[test]
fn actuators_are_allow_listed_rate_limited_and_locks_need_confirmation() {
    let mut guard = ActuatorGuard::new(3);
    guard.allow("light.cucina", &["on", "off"]);
    guard.allow("lock.ingresso", &["unlock"]);
    assert_eq!(guard.check("light.cucina", "on", 0), Ok(Gate::Allowed));
    assert!(guard.check("light.cucina", "explode", 1).is_err());
    assert!(guard.check("light.bagno", "on", 2).is_err());
    assert!(guard.check("lock.ingresso", "unlock", 3).is_err());
    assert_eq!(
        guard.check("lock.ingresso", "unlock", 61_000),
        Ok(Gate::NeedsConfirmation)
    );
}

#[test]
fn state_sync_is_idempotent_and_detects_conflicts() {
    let mut sync = StateSync::new();
    let state = |v: &str, n| EntityState {
        value: v.to_owned(),
        version: n,
    };
    assert_eq!(sync.merge("light.a", state("on", 1)), Ok(Merge::Applied));
    assert_eq!(sync.merge("light.a", state("on", 1)), Ok(Merge::Duplicate));
    assert_eq!(sync.merge("light.a", state("off", 1)), Ok(Merge::Conflict));
    assert_eq!(sync.merge("light.a", state("off", 2)), Ok(Merge::Applied));
    assert_eq!(sync.merge("light.a", state("on", 1)), Ok(Merge::Duplicate));
    assert_eq!(sync.get("light.a").map(|s| s.value.as_str()), Some("off"));
}

#[test]
fn camera_urls_are_private_and_credential_free() {
    assert_eq!(
        validate_stream_url("rtsp://192.168.1.50:554/stream1").expect("ok"),
        "192.168.1.50/stream1"
    );
    assert!(validate_stream_url("rtsps://10.0.0.7/cam").is_ok());
    for bad in [
        "http://192.168.1.50/x",
        "rtsp://admin:pass@192.168.1.50/x",
        "rtsp://8.8.8.8/x",
        "rtsp://camera.example.com/x",
        "rtsp://127.0.0.1/x",
        "rtsp://192.168.1.50/../etc",
        "rtsp://192.168.1.50/a b",
    ] {
        assert!(validate_stream_url(bad).is_err(), "{bad}");
    }
}

#[test]
fn camera_listening_is_explicit_scheduled_and_never_private() {
    let policy = ListeningPolicy {
        camera: "ingresso".to_owned(),
        zone: "ingresso".to_owned(),
        private_zone: false,
        enabled_by_user: true,
        from_hour: 22,
        to_hour: 6,
        indicator: true,
    };
    assert!(policy.may_listen(23, false));
    assert!(!policy.may_listen(12, false));
    assert!(!policy.may_listen(23, true));
    assert!(
        !ListeningPolicy {
            private_zone: true,
            ..policy.clone()
        }
        .may_listen(23, false)
    );
    assert!(
        !ListeningPolicy {
            enabled_by_user: false,
            ..policy.clone()
        }
        .may_listen(23, false)
    );
    assert!(
        !ListeningPolicy {
            indicator: false,
            ..policy
        }
        .may_listen(23, false)
    );
}

#[test]
fn sound_events_are_purged_after_retention() {
    let mut log = EventLog::new();
    for i in 0..5u64 {
        log.record(SoundEvent {
            camera: "c".to_owned(),
            kind: SoundKind::Dog,
            confidence_permille: 900,
            at_ms: i * 1_000,
        });
    }
    assert_eq!(log.purge(4_500, 2_000), 3);
    assert_eq!(log.len(), 2);
    assert_eq!(log.purge(100_000, 2_000), 2);
    assert!(log.is_empty());
}

#[test]
fn discovery_plan_puts_consented_actuator_tests_last() {
    let caps: Vec<CapabilityId> = [
        "actuator.motor",
        "sensor.light",
        "audio.capture",
        "speech.wake",
        "compute.cpu",
    ]
    .iter()
    .map(|c| CapabilityId::parse(c).expect("id"))
    .collect();
    let probes = plan(&caps);
    assert_eq!(probes.len(), 4);
    let last = probes.last().expect("ultimo");
    assert_eq!(last.kind, ProbeKind::ActuatorSelfTest);
    assert!(last.needs_consent);
    assert!(probes[..3].iter().all(|p| !p.needs_consent));
}

#[test]
fn limits_start_conservative_and_gain_calibration_stays_in_range() {
    let declared = JointLimits {
        max_speed_mm_s: 500,
        max_force_dn: 80,
    };
    assert_eq!(
        conservative_limits(declared),
        JointLimits {
            max_speed_mm_s: 250,
            max_force_dn: 40
        }
    );
    let readings = [(0, 400), (10, 310), (20, 305), (60, 300)];
    assert_eq!(calibrate_gain(&readings, 300, -20, 40), Some(20));
    assert_eq!(calibrate_gain(&[], 300, -20, 40), None);
    assert_eq!(calibrate_gain(&[(80, 300)], 300, -20, 40), None);
}
