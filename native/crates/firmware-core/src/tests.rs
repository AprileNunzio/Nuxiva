use crate::*;

fn profile(board: Board, modules: &[&str]) -> FirmwareProfile {
    FirmwareProfile {
        board,
        modules: modules.iter().map(|m| (*m).to_owned()).collect(),
        production: true,
    }
}

#[test]
fn plan_sums_resources_and_scopes() {
    let built = plan(&profile(Board::Esp32S3, &["wake_word", "env_sensor"])).expect("plan");
    assert_eq!(built.ram_kb, 128 + 64 + 6);
    assert!(built.scopes.contains(&"audio.capture"));
    assert!(built.hardening.secure_boot && built.hardening.dual_partition);
}

#[test]
fn plan_rejects_unknown_duplicate_and_overflow() {
    assert_eq!(
        plan(&profile(Board::Esp32, &["nope"])).expect_err("unknown"),
        FirmwareError::UnknownModule
    );
    assert_eq!(
        plan(&profile(Board::Esp32, &["relay_out", "relay_out"])).expect_err("dup"),
        FirmwareError::DuplicateModule
    );
    let all = [
        "wake_word",
        "opus_stream",
        "speaker_out",
        "small_display",
        "led_strip",
        "env_sensor",
        "presence_radar",
        "relay_out",
    ];
    assert_eq!(
        plan(&profile(Board::Esp32, &all)).expect_err("ram"),
        FirmwareError::RamBudget
    );
}

#[test]
fn plan_rejects_flash_overflow() {
    let all = ["wake_word", "opus_stream", "small_display"];
    let err = plan(&profile(Board::Esp32C3, &all)).expect_err("flash");
    assert_eq!(err, FirmwareError::FlashBudget);
}

#[test]
fn development_profile_keeps_ota_signing() {
    let mut dev = profile(Board::Esp32, &["env_sensor"]);
    dev.production = false;
    let built = plan(&dev).expect("plan");
    assert!(!built.hardening.secure_boot && built.hardening.signed_ota);
}

#[test]
fn ota_confirms_after_health() {
    let mut ota = Ota::new(Slot::A, 1, 100);
    assert_eq!(ota.begin(2, true, 0).expect("begin"), Slot::B);
    assert_eq!(ota.boot_pending().expect("boot"), Slot::B);
    assert_eq!(ota.tick(50), Outcome::Waiting);
    ota.confirm().expect("confirm");
    assert_eq!((ota.active(), ota.version()), (Slot::B, 2));
    assert_eq!(ota.tick(500), Outcome::Idle);
}

#[test]
fn ota_rolls_back_without_confirmation() {
    let mut ota = Ota::new(Slot::A, 1, 100);
    ota.begin(2, true, 10).expect("begin");
    ota.boot_pending().expect("boot");
    assert_eq!(ota.tick(110), Outcome::RolledBack);
    assert_eq!((ota.active(), ota.version()), (Slot::A, 1));
}

#[test]
fn ota_refuses_unsigned_and_downgrade() {
    let mut ota = Ota::new(Slot::A, 5, 100);
    assert_eq!(ota.begin(6, false, 0), Err(FirmwareError::UnsignedImage));
    assert_eq!(ota.begin(5, true, 0), Err(FirmwareError::Downgrade));
    assert_eq!(ota.confirm(), Err(FirmwareError::NoPendingUpdate));
}

fn guard() -> Guard {
    Guard::new(
        &["relay"],
        Limits {
            max_level: 100,
            max_on_ms: 10_000,
            heartbeat_ms: 2_000,
        },
        0,
    )
}

#[test]
fn actuator_only_allowed_names_and_levels() {
    let mut g = guard();
    assert_eq!(g.command("relay", 50, 0), Ok(50));
    assert_eq!(g.command("valve", 10, 0), Err(FirmwareError::Actuator));
    assert_eq!(g.command("relay", 101, 0), Err(FirmwareError::Actuator));
}

#[test]
fn actuator_returns_to_safe_state_when_silent() {
    let mut g = guard();
    g.command("relay", 80, 0).expect("cmd");
    assert!(!g.tick(1_500));
    g.heartbeat(1_500);
    assert!(!g.tick(3_000));
    assert!(g.tick(4_000));
    assert_eq!(g.level(), 0);
}

#[test]
fn actuator_limits_continuous_on_time() {
    let mut g = guard();
    g.command("relay", 80, 0).expect("cmd");
    for t in (1_000..=10_000).step_by(1_000) {
        g.heartbeat(t);
        assert!(!g.tick(t));
    }
    g.heartbeat(11_000);
    assert!(g.tick(11_000));
}
