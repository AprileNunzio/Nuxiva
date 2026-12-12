use nuxiva_cam_zone::{Point, Polygon, Rect};

use crate::color::{Color, dominant, name};
use crate::covered::{Covering, Visibility};
use crate::obs::Obs;
use crate::plate::{Format, parse};
use crate::{approach, covered, cry, fall, parked};

fn o(t_ms: u64, x: f32, y: f32, w: f32, h: f32) -> Obs {
    Obs {
        t_ms,
        bbox: Rect { x, y, w, h },
    }
}

fn zone() -> Polygon {
    Polygon {
        points: vec![
            Point { x: 0.3, y: 0.3 },
            Point { x: 1.0, y: 0.3 },
            Point { x: 1.0, y: 1.0 },
            Point { x: 0.3, y: 1.0 },
        ],
    }
}

#[test]
fn italian_plates() {
    let p = parse("fx 123 ab").unwrap_or_else(|| unreachable!());
    assert_eq!(
        (p.text.as_str(), p.format, p.corrections),
        ("FX123AB", Format::Current, 0)
    );
    let fixed = parse("FX1Z3A8").map(|p| (p.text, p.corrections));
    assert_eq!(fixed, Some(("FX123AB".to_owned(), 2)));
    assert_eq!(parse("RM-123456").map(|p| p.format), Some(Format::Legacy));
    assert_eq!(parse("XX1234"), None);
    assert_eq!(parse("IO123AB").map(|p| p.text), None);
    assert_eq!(parse(&"A".repeat(40)), None);
}

#[test]
fn colors() {
    assert_eq!(name(200, 20, 20), Color::Red);
    assert_eq!(name(20, 20, 20), Color::Black);
    assert_eq!(name(240, 240, 240), Color::White);
    assert_eq!(name(120, 120, 125), Color::Gray);
    assert_eq!(name(20, 40, 200), Color::Blue);
    assert_eq!(name(30, 160, 40), Color::Green);
    assert_eq!(name(110, 60, 20), Color::Brown);
    let mixed = dominant(&[[200, 20, 20], [210, 25, 25], [20, 20, 20]], 2);
    assert_eq!(mixed.first().map(|s| s.color), Some(Color::Red));
    assert!(dominant(&[], 2).is_empty());
}

#[test]
fn falls() {
    let standing = [o(0, 0.4, 0.2, 0.1, 0.4), o(500, 0.4, 0.25, 0.1, 0.4)];
    let lying: Vec<Obs> = (0..6u64)
        .map(|i| o(1000 + i * 500, 0.35, 0.6, 0.3, 0.12))
        .collect();
    let both: Vec<Obs> = standing.iter().chain(lying.iter()).copied().collect();
    assert!(fall::detect(&both).is_some());
    assert!(fall::detect(&standing).is_none());
    let short: Vec<Obs> = standing
        .iter()
        .chain(lying.iter().take(2))
        .copied()
        .collect();
    assert!(fall::detect(&short).is_none());
    let mut moving = both.clone();
    if let Some(last) = moving.last_mut() {
        last.bbox.x = 0.7;
    }
    assert!(fall::detect(&moving).is_none());
}

#[test]
fn approach_and_parked() {
    let walking = [
        o(0, 0.6, 0.4, 0.1, 0.2),
        o(500, 0.6, 0.4, 0.14, 0.28),
        o(1000, 0.58, 0.4, 0.2, 0.4),
    ];
    assert!(approach::detect(&walking, &zone()).is_some());
    let leaving = [walking[2], walking[1], walking[0]].map(|mut x| {
        x.t_ms = 1000 - x.t_ms;
        x
    });
    assert!(approach::detect(&leaving, &zone()).is_none());
    let car: Vec<Obs> = (0..10u64)
        .map(|i| o(i * 1000, 0.5, 0.5, 0.3, 0.2))
        .collect();
    assert_eq!(
        parked::detect(&car, &zone(), 5000).map(|p| p.dwell_ms),
        Some(9000)
    );
    assert!(parked::detect(&car, &zone(), 20000).is_none());
    let outside: Vec<Obs> = (0..10u64)
        .map(|i| o(i * 1000, 0.0, 0.0, 0.1, 0.1))
        .collect();
    assert!(parked::detect(&outside, &zone(), 1000).is_none());
}

#[test]
fn covered_faces() {
    let full = Visibility {
        face: 0.9,
        left_eye: 0.9,
        right_eye: 0.9,
        nose: 0.9,
        mouth: 0.9,
    };
    assert_eq!(covered::detect(full), None);
    assert_eq!(
        covered::detect(Visibility {
            nose: 0.1,
            mouth: 0.1,
            ..full
        }),
        Some(Covering::LowerFace)
    );
    assert_eq!(
        covered::detect(Visibility {
            left_eye: 0.0,
            right_eye: 0.1,
            ..full
        }),
        Some(Covering::Eyes)
    );
    assert_eq!(
        covered::detect(Visibility {
            left_eye: 0.0,
            right_eye: 0.0,
            nose: 0.0,
            mouth: 0.0,
            ..full
        }),
        Some(Covering::Full)
    );
    assert_eq!(
        covered::detect(Visibility {
            face: 0.2,
            nose: 0.0,
            mouth: 0.0,
            ..full
        }),
        None
    );
    assert_eq!(
        covered::detect(Visibility {
            face: f32::NAN,
            ..full
        }),
        None
    );
}

#[allow(clippy::cast_possible_truncation)]
fn tone(rate: u32, seconds: u32, freq: f64, burst: bool) -> Vec<f32> {
    let n = rate.saturating_mul(seconds);
    (0..n)
        .map(|i| {
            let secs = f64::from(i) / f64::from(rate);
            let phase = 2.0 * std::f64::consts::PI * freq * secs;
            let carrier = 0.3 * phase.sin() + 0.15 * (2.0 * phase).sin();
            let gate = if burst && (secs * 1.5).fract() >= 0.6 {
                0.0
            } else {
                1.0
            };
            (carrier * gate) as f32
        })
        .collect()
}

#[test]
fn cry_detection() {
    let rate = 16000;
    assert!(cry::detect(&tone(rate, 4, 450.0, true), rate).is_some());
    assert!(cry::detect(&tone(rate, 4, 100.0, true), rate).is_none());
    assert!(cry::detect(&vec![0.0; 64000], rate).is_none());
    assert!(cry::detect(&tone(rate, 1, 450.0, true), rate).is_none());
    assert!(cry::detect(&tone(rate, 4, 450.0, true), 100).is_none());
}
