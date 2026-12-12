use nuxiva_cam_event::{Kind, SceneEvent, Source};

use crate::{Action, ArmMode, Context, Occupancy, Rule, RuleError, State, Window, evaluate};

fn event() -> SceneEvent {
    SceneEvent {
        camera: "door".into(),
        room: "hall".into(),
        kind: Kind::Person,
        source: Source::Detector,
        label: "Persona sconosciuta".into(),
        confidence: 0.9,
        at_ms: 1_800_000_000_000,
        zone: String::new(),
        bbox: None,
        text: String::new(),
        clip: String::new(),
    }
}

fn rule() -> Rule {
    Rule {
        id: "intruder".into(),
        name: "Intruso".into(),
        enabled: true,
        kinds: vec![Kind::Person],
        cameras: vec![],
        rooms: vec![],
        zones: vec![],
        labels: vec![],
        min_confidence: 0.5,
        modes: vec![ArmMode::Away],
        occupancy: Occupancy::Empty,
        window: None,
        cooldown_s: 60,
        actions: vec![
            Action::Notify {
                text: "{label} su {camera} ({room})".into(),
            },
            Action::Record { seconds: 30 },
        ],
    }
}

fn ctx() -> Context {
    Context {
        mode: ArmMode::Away,
        occupied: false,
        minute_of_day: 600,
        now_ms: 1_800_000_000_000,
    }
}

#[test]
fn fires_with_templated_text() {
    let mut state = State::new();
    let fired = evaluate(&[rule()], &ctx(), &event(), &mut state);
    assert_eq!(fired.len(), 1);
    assert_eq!(
        fired.first().and_then(|f| f.actions.first()),
        Some(&Action::Notify {
            text: "Persona sconosciuta su door (hall)".into()
        })
    );
}

#[test]
fn respects_mode_occupancy_confidence_and_filters() {
    let mut state = State::new();
    let mut c = ctx();
    c.occupied = true;
    assert!(evaluate(&[rule()], &c, &event(), &mut state).is_empty());
    let mut c = ctx();
    c.mode = ArmMode::Disarmed;
    assert!(evaluate(&[rule()], &c, &event(), &mut state).is_empty());
    let mut e = event();
    e.confidence = 0.1;
    assert!(evaluate(&[rule()], &ctx(), &e, &mut state).is_empty());
    let mut r = rule();
    r.cameras = vec!["garden".into()];
    assert!(evaluate(&[r], &ctx(), &event(), &mut state).is_empty());
    let mut r = rule();
    r.labels = vec!["sconosciuta".into()];
    assert_eq!(evaluate(&[r], &ctx(), &event(), &mut state).len(), 1);
}

#[test]
fn cooldown_blocks_repeats_then_allows() {
    let mut state = State::new();
    assert_eq!(evaluate(&[rule()], &ctx(), &event(), &mut state).len(), 1);
    let mut c = ctx();
    c.now_ms += 30_000;
    assert!(evaluate(&[rule()], &c, &event(), &mut state).is_empty());
    c.now_ms += 31_000;
    assert_eq!(evaluate(&[rule()], &c, &event(), &mut state).len(), 1);
}

#[test]
fn window_wraps_midnight() {
    let w = Window {
        from_min: 1320,
        to_min: 360,
    };
    assert!(w.contains(1400) && w.contains(10) && !w.contains(720));
    let mut r = rule();
    r.window = Some(w);
    let mut state = State::new();
    assert!(evaluate(&[r], &ctx(), &event(), &mut state).is_empty());
}

#[test]
fn invalid_rules_never_fire_and_are_reported() {
    let mut r = rule();
    r.actions = vec![Action::Record { seconds: 1 }];
    assert_eq!(r.validate(), Err(RuleError::Action));
    let mut state = State::new();
    assert!(evaluate(&[r], &ctx(), &event(), &mut state).is_empty());
    let mut r = rule();
    r.id = "../x".into();
    assert_eq!(r.validate(), Err(RuleError::Id));
    let mut r = rule();
    r.min_confidence = f32::NAN;
    assert_eq!(r.validate(), Err(RuleError::Confidence));
    let mut r = rule();
    r.actions.clear();
    assert_eq!(r.validate(), Err(RuleError::Limits));
}

#[test]
fn json_rejects_unknown_action() {
    let bad = r#"{"type":"shell","cmd":"x"}"#;
    assert!(serde_json::from_str::<Action>(bad).is_err());
}
