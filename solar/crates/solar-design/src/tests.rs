use super::*;

const KINDS: [ThemeKind; 3] = [ThemeKind::Light, ThemeKind::Dark, ThemeKind::HighContrast];

#[test]
fn every_theme_meets_wcag_aa() {
    for kind in KINDS {
        assert!(
            Theme::new(kind, MotionPreference::Full).accessible(),
            "{kind:?}"
        );
    }
}

#[test]
fn contrast_extremes() {
    let ratio = contrast_ratio(Rgb(0, 0, 0), Rgb(255, 255, 255));
    assert!((ratio - 21.0).abs() < 0.01);
    assert!((contrast_ratio(Rgb(9, 9, 9), Rgb(9, 9, 9)) - 1.0).abs() < f64::EPSILON);
}

#[test]
fn breakpoints_follow_spec() {
    assert_eq!(breakpoint_for(360), Breakpoint::Compact);
    assert_eq!(breakpoint_for(719), Breakpoint::Compact);
    assert_eq!(breakpoint_for(768), Breakpoint::Medium);
    assert_eq!(breakpoint_for(1280), Breakpoint::Expanded);
    assert_eq!(breakpoint_for(1920), Breakpoint::Wide);
    assert_eq!(MIN_TOUCH_TARGET, 44);
}

#[test]
fn reduced_motion_disables_animation() {
    let theme = Theme::new(ThemeKind::Dark, MotionPreference::Reduced);
    assert_eq!(theme.motion.base_ms, 0);
    assert!(!theme.motion.parallax);
}

#[test]
fn exports_tokens_as_json() {
    let json = Theme::new(ThemeKind::Light, MotionPreference::Full)
        .to_json()
        .expect("json");
    assert!(json.contains("\"kind\":\"light\""));
    assert_eq!(Rgb(255, 0, 16).hex(), "#ff0010");
}
