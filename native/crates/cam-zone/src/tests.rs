use crate::{
    Direction, FrameStats, Line, Mode, Point, Polygon, Rect, Tamper, detect, mask_filter,
    valid_masks,
};

fn p(x: f32, y: f32) -> Point {
    Point { x, y }
}

fn square() -> Polygon {
    Polygon {
        points: vec![p(0.2, 0.2), p(0.8, 0.2), p(0.8, 0.8), p(0.2, 0.8)],
    }
}

#[test]
fn polygon_membership() {
    let z = square();
    assert!(z.valid());
    assert!(z.contains(p(0.5, 0.5)));
    assert!(!z.contains(p(0.1, 0.5)));
    assert!(!z.contains(p(0.5, 0.9)));
}

#[test]
fn polygon_modes() {
    let z = square();
    let straddle = Rect {
        x: 0.1,
        y: 0.4,
        w: 0.2,
        h: 0.2,
    };
    assert!(z.hits(straddle, Mode::Any));
    assert!(!z.hits(straddle, Mode::Full));
    let inside = Rect {
        x: 0.4,
        y: 0.4,
        w: 0.1,
        h: 0.1,
    };
    assert!(z.hits(inside, Mode::Full));
    assert!(z.hits(inside, Mode::Center));
}

#[test]
fn polygon_validation() {
    assert!(
        !Polygon {
            points: vec![p(0.0, 0.0), p(1.0, 1.0)]
        }
        .valid()
    );
    assert!(
        !Polygon {
            points: vec![p(0.0, 0.0), p(1.0, 1.0), p(f32::NAN, 0.5)]
        }
        .valid()
    );
    assert!(
        !Polygon {
            points: vec![p(0.0, 0.0); 33]
        }
        .valid()
    );
}

#[test]
fn line_crossing_direction() {
    let l = Line {
        a: p(0.5, 0.0),
        b: p(0.5, 1.0),
    };
    assert!(l.valid());
    let right = l.crossing(p(0.2, 0.5), p(0.8, 0.5));
    let left = l.crossing(p(0.8, 0.5), p(0.2, 0.5));
    assert!(right.is_some() && left.is_some());
    assert_ne!(right, left);
    assert_eq!(l.crossing(p(0.1, 0.5), p(0.3, 0.5)), None);
    assert_eq!(l.crossing(p(0.2, 1.5), p(0.8, 1.6)), None);
    assert!(matches!(right, Some(Direction::AToB | Direction::BToA)));
}

#[test]
fn masks() {
    let m = [Rect {
        x: 0.1,
        y: 0.1,
        w: 0.2,
        h: 0.2,
    }];
    assert!(valid_masks(&m));
    let f = mask_filter(&m).unwrap_or_default();
    assert!(f.starts_with("drawbox=x=iw*0.1000"));
    assert_eq!(mask_filter(&[]), None);
    assert_eq!(
        mask_filter(&[Rect {
            x: 0.9,
            y: 0.0,
            w: 0.5,
            h: 0.5
        }]),
        None
    );
}

#[test]
fn tamper_detection() {
    let base = FrameStats {
        luma: 0.5,
        sharpness: 0.4,
        shift: 0.0,
    };
    assert_eq!(
        detect(base, FrameStats { luma: 0.01, ..base }),
        Some(Tamper::Covered)
    );
    assert_eq!(
        detect(base, FrameStats { luma: 0.99, ..base }),
        Some(Tamper::Blinded)
    );
    assert_eq!(
        detect(
            base,
            FrameStats {
                sharpness: 0.05,
                ..base
            }
        ),
        Some(Tamper::Defocused)
    );
    assert_eq!(
        detect(base, FrameStats { shift: 0.5, ..base }),
        Some(Tamper::Moved)
    );
    assert_eq!(detect(base, base), None);
    assert_eq!(
        detect(
            base,
            FrameStats {
                luma: f32::NAN,
                ..base
            }
        ),
        None
    );
}
