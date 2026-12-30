use crate::*;

const FULL: Grants = Grants {
    overlay_window: true,
    microphone: true,
    foreground_service: true,
    remote_mic: false,
    screen_on: true,
    battery_ok: true,
};

#[test]
fn phone_with_grants_listens_in_background_with_overlay() {
    let s = resolve(Platform::Phone, FULL);
    assert_eq!(
        (s.overlay, s.listening, s.input),
        (Overlay::Window, Listening::Background, Input::Touch)
    );
    assert!(scopes(&s).contains(&"os.background_listen"));
}

#[test]
fn phone_falls_back_when_battery_low() {
    let s = resolve(
        Platform::Phone,
        Grants {
            battery_ok: false,
            ..FULL
        },
    );
    assert_eq!(s.listening, Listening::ForegroundOnly);
    let s = resolve(
        Platform::Phone,
        Grants {
            battery_ok: false,
            screen_on: false,
            ..FULL
        },
    );
    assert_eq!(s.listening, Listening::PushToTalk);
}

#[test]
fn tv_never_claims_background_listening() {
    let s = resolve(Platform::Tv, FULL);
    assert_eq!(
        (s.listening, s.input, s.min_text_sp),
        (Listening::ForegroundOnly, Input::Dpad, 24)
    );
    assert!(scopes(&s).contains(&"os.background_listen.absent"));
    let s = resolve(
        Platform::Tv,
        Grants {
            remote_mic: true,
            ..FULL
        },
    );
    assert_eq!(s.listening, Listening::PushToTalk);
    let s = resolve(
        Platform::Tv,
        Grants {
            overlay_window: false,
            screen_on: false,
            ..FULL
        },
    );
    assert_eq!(
        (s.overlay, s.listening),
        (Overlay::Ambient, Listening::None)
    );
}

#[test]
fn no_microphone_means_no_capture_scope() {
    let s = resolve(
        Platform::Tablet,
        Grants {
            microphone: false,
            ..FULL
        },
    );
    assert_eq!(s.listening, Listening::None);
    assert!(!scopes(&s).contains(&"audio.capture"));
    assert!(s.notes.contains(&"surface.note.no_microphone"));
}

#[test]
fn wall_panel_is_always_on_ambient() {
    let s = resolve(Platform::WallPanel, FULL);
    assert!(s.always_on_display);
    assert_eq!(s.overlay, Overlay::Ambient);
}

#[test]
fn platform_parse_is_strict() {
    assert_eq!(Platform::parse("tv"), Ok(Platform::Tv));
    assert_eq!(Platform::parse("TV"), Err(SurfaceError::Platform));
    let s = resolve(Platform::Phone, Grants::default());
    assert_eq!(s.overlay, Overlay::Notification);
}

#[test]
fn coded_resolution_matches_typed_resolution() {
    let json: serde_json::Value = serde_json::from_str(&resolve_coded(2, 0b11_0011)).expect("json");
    assert_eq!(json["platform"], "tv");
    assert_eq!(json["listening"], "foreground_only");
    assert_eq!(json["input"], "dpad");
    let bad: serde_json::Value = serde_json::from_str(&resolve_coded(9, 0)).expect("json");
    assert_eq!(bad["error"], "surface.error.platform");
    assert_eq!(
        Grants::from_mask(0b100_001),
        Grants {
            overlay_window: true,
            battery_ok: true,
            ..Grants::default()
        }
    );
}
