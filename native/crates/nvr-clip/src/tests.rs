use nuxiva_nvr_core::{Catalog, Segment, Tier};

use crate::*;

fn catalog() -> Catalog {
    let mut c = Catalog::new();
    for i in 0..6u64 {
        let _ = c.insert(Segment {
            id: format!("s{i}"),
            camera: "cam1".to_owned(),
            start_ms: i.saturating_mul(60_000),
            duration_ms: 60_000,
            bytes: 10,
            tier: Tier::Continuous,
            audio: false,
            video: true,
        });
    }
    c
}

fn req(start: u64, end: u64) -> ClipRequest {
    ClipRequest {
        camera: "cam1".to_owned(),
        event_start_ms: start,
        event_end_ms: end,
        pre_ms: 5_000,
        post_ms: 5_000,
    }
}

#[test]
fn plans_segments_with_trims() {
    let p = plan_clip(&catalog(), &req(130_000, 150_000)).unwrap_or_else(|_| unreachable!());
    assert_eq!(p.segments, vec!["s2".to_owned()]);
    assert_eq!(p.trim_start_ms, 5_000);
    assert_eq!(p.trim_end_ms, 25_000);
}

#[test]
fn spans_multiple_segments() {
    let p = plan_clip(&catalog(), &req(110_000, 130_000)).unwrap_or_else(|_| unreachable!());
    assert_eq!(p.segments.len(), 2);
}

#[test]
fn rejects_bad_requests() {
    assert_eq!(
        plan_clip(&catalog(), &req(10, 5)),
        Err(ClipError::InvalidRange)
    );
    let mut r = req(0, 10);
    r.camera = "../x".to_owned();
    assert_eq!(plan_clip(&catalog(), &r), Err(ClipError::InvalidCamera));
    assert_eq!(
        plan_clip(&catalog(), &req(0, 4_000_000)),
        Err(ClipError::TooLong)
    );
    assert_eq!(
        plan_clip(&catalog(), &req(900_000, 910_000)),
        Err(ClipError::Empty)
    );
}
