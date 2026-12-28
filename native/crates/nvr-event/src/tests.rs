use nuxiva_nvr_infer::Detection;
use nuxiva_nvr_track::{Tracker, TrackerConfig};

use crate::*;

fn det(score: u16) -> Detection {
    Detection {
        class: "person".to_owned(),
        score_permille: score,
        x: 100,
        y: 100,
        w: 200,
        h: 300,
    }
}

fn run(score: u16) -> Vec<Notice> {
    let mut tracker = Tracker::new(TrackerConfig {
        min_hits: 2,
        max_age_ms: 1_000,
        match_iou_permille: 300,
    });
    let mut builder = EventBuilder::new(
        "cam1",
        EventConfig {
            update_every_ms: 1_000,
            min_score_permille: 500,
        },
    );
    let mut all = Vec::new();
    for i in 0..8u64 {
        let now = i.saturating_mul(500);
        let ch = tracker.update(now, &[det(score)]);
        all.extend(builder.apply(now, &ch));
    }
    let ch = tracker.update(10_000, &[]);
    all.extend(builder.apply(10_000, &ch));
    all
}

#[test]
fn full_lifecycle_new_update_end() {
    let n = run(800);
    assert_eq!(n.first().map(|x| x.kind), Some(NoticeKind::New));
    assert!(n.iter().any(|x| x.kind == NoticeKind::Update));
    assert_eq!(n.last().map(|x| x.kind), Some(NoticeKind::End));
    let ids: std::collections::BTreeSet<_> = n.iter().map(|x| x.event.id.clone()).collect();
    assert_eq!(ids.len(), 1);
}

#[test]
fn low_score_never_creates_event() {
    assert!(run(300).is_empty());
}

#[test]
fn update_is_throttled() {
    let n = run(800);
    assert!(n.iter().filter(|x| x.kind == NoticeKind::Update).count() <= 4);
}
