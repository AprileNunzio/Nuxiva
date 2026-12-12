use nuxiva_bus_core::valid_topic;

use crate::{BBox, EventError, Kind, SceneEvent, Source};

fn sample() -> SceneEvent {
    SceneEvent {
        camera: "a1b2c3".into(),
        room: "kitchen".into(),
        kind: Kind::Package,
        source: Source::Detector,
        label: "pacco".into(),
        confidence: 0.9,
        at_ms: 1_800_000_000_000,
        zone: "porch".into(),
        bbox: Some(BBox {
            x: 0.1,
            y: 0.1,
            w: 0.2,
            h: 0.3,
        }),
        text: String::new(),
        clip: String::new(),
    }
}

#[test]
fn valid_event_and_topic() {
    let e = sample();
    assert_eq!(e.validate(), Ok(()));
    assert!(valid_topic(&e.topic()));
}

#[test]
fn rejects_bad_fields() {
    let mut e = sample();
    e.camera = "A/../b".into();
    assert_eq!(e.validate(), Err(EventError::Camera));
    let mut e = sample();
    e.confidence = f32::NAN;
    assert_eq!(e.validate(), Err(EventError::Confidence));
    let mut e = sample();
    e.at_ms = 0;
    assert_eq!(e.validate(), Err(EventError::Timestamp));
    let mut e = sample();
    e.bbox = Some(BBox {
        x: 0.9,
        y: 0.0,
        w: 0.0,
        h: 0.1,
    });
    assert_eq!(e.validate(), Err(EventError::BBox));
    let mut e = sample();
    e.label = "x\u{0}y".into();
    assert_eq!(e.validate(), Err(EventError::Label));
    let mut e = sample();
    e.text = "a".repeat(2001);
    assert_eq!(e.validate(), Err(EventError::Text));
}

#[test]
fn json_roundtrip_denies_unknown_kind() {
    let json = serde_json::to_string(&sample()).unwrap_or_default();
    let back: Result<SceneEvent, _> = serde_json::from_str(&json);
    assert_eq!(back.ok(), Some(sample()));
    let bad = json.replace("\"package\"", "\"nope\"");
    assert!(serde_json::from_str::<SceneEvent>(&bad).is_err());
}
