use nuxiva_nvr_infer::{Detection, Detector, Frame};

use crate::OnnxDetector;
use crate::decode::{FIELDS, decode, expected_rows};

#[test]
fn row_count_matches_yolox_layout() {
    assert_eq!(expected_rows(416), 3549);
}

fn set(raw: &mut [f32], at: usize, value: f32) {
    if let Some(slot) = raw.get_mut(at) {
        *slot = value;
    }
}

#[test]
fn decode_rejects_wrong_length_and_maps_classes() {
    assert!(decode(&[0.0; 10], 416, 0.3).is_empty());
    let mut raw = vec![0f32; expected_rows(416) * FIELDS];
    for (at, v) in [(0, 0.5), (1, 0.5), (2, 1.0), (3, 1.0), (4, 0.9), (5, 0.9)] {
        set(&mut raw, at, v);
    }
    let d = decode(&raw, 416, 0.3);
    assert_eq!(d.len(), 1);
    assert_eq!(d.first().map(|x| x.class.as_str()), Some("person"));
    assert!(d.first().is_some_and(|x| x.score_permille >= 800));
    let mut other = raw.clone();
    set(&mut other, 5, 0.0);
    set(&mut other, 65, 0.9);
    assert!(decode(&other, 416, 0.3).is_empty());
}

#[test]
fn real_model_runs_when_available() {
    let Ok(path) = std::env::var("NUXIVA_TEST_ONNX") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap_or_default();
    let Ok(mut det) = OnnxDetector::load(&bytes, 416, 0.3) else {
        assert!(bytes.is_empty(), "model did not load");
        return;
    };
    let data = vec![114u8; 416 * 416 * 3];
    let frame = Frame {
        width: 416,
        height: 416,
        data: &data,
    };
    assert!(
        det.detect(&frame)
            .unwrap_or_default()
            .iter()
            .all(Detection::valid)
    );
    let short = Frame {
        width: 416,
        height: 416,
        data: data.get(..10).unwrap_or(&[]),
    };
    assert!(det.detect(&short).is_err());
    if let Ok(img) = std::env::var("NUXIVA_TEST_RGB") {
        let rgb = std::fs::read(img).unwrap_or_default();
        let frame = Frame {
            width: 416,
            height: 416,
            data: &rgb,
        };
        let found = det.detect(&frame).unwrap_or_default();
        let wanted = std::env::var("NUXIVA_TEST_CLASS").unwrap_or_default();
        assert!(found.iter().any(|d| d.class == wanted), "{found:?}");
    }
}
