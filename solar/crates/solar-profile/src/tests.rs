use super::*;

fn window(app: &str) -> WindowState {
    WindowState {
        app: app.to_owned(),
        x: 10.0,
        y: 10.0,
        width: 60.0,
        height: 70.0,
        mode: WindowMode::Floating,
        desktop: 0,
        minimized: false,
    }
}

#[test]
fn default_round_trips() {
    let profile = Profile::default();
    let bytes = profile.to_json().expect("json");
    assert_eq!(Profile::from_json(&bytes).expect("parse"), profile);
}

#[test]
fn window_modes_round_trip() {
    let mut profile = Profile::default();
    let mut snapped = window("files");
    snapped.mode = WindowMode::Quarter(Corner::BottomLeft);
    profile.windows.push(snapped);
    let bytes = profile.to_json().expect("json");
    assert_eq!(Profile::from_json(&bytes).expect("parse"), profile);
}

#[test]
fn rejects_bad_geometry() {
    for mutate in [
        |w: &mut WindowState| w.x = f32::NAN,
        |w: &mut WindowState| w.width = 0.0,
        |w: &mut WindowState| w.height = 101.0,
        |w: &mut WindowState| w.y = -1.0,
        |w: &mut WindowState| w.desktop = 8,
        |w: &mut WindowState| w.app = "../x".to_owned(),
    ] {
        let mut w = window("files");
        mutate(&mut w);
        let mut profile = Profile::default();
        profile.windows.push(w);
        assert!(profile.validate().is_err());
    }
}

#[test]
fn rejects_oversized_and_malformed_input() {
    assert!(Profile::from_json(&vec![b' '; MAX_PROFILE_BYTES + 1]).is_err());
    assert!(Profile::from_json(b"{").is_err());
    assert!(Profile::from_json(br#"{"theme":"neon"}"#).is_err());
    let crowded = Profile {
        pinned: vec!["a".to_owned(); 65],
        ..Profile::default()
    };
    assert!(crowded.validate().is_err());
    let bright = Profile {
        accent: 0x0100_0000,
        ..Profile::default()
    };
    assert!(bright.validate().is_err());
}

#[test]
fn removing_an_app_cleans_everything() {
    let mut profile = Profile::default();
    profile.pinned.push("solar".to_owned());
    profile.windows.push(window("solar"));
    profile.windows.push(window("files"));
    profile.without_app("solar");
    assert!(profile.pinned.is_empty());
    assert_eq!(profile.windows.len(), 1);
}
