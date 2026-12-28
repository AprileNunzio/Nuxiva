use nuxiva_nvr_infer::Detection;

use crate::*;

fn cfg() -> TrackerConfig {
    TrackerConfig {
        min_hits: 3,
        max_age_ms: 2_000,
        match_iou_permille: 300,
    }
}

fn det(class: &str, x: u16, score: u16) -> Detection {
    Detection {
        class: class.to_owned(),
        score_permille: score,
        x,
        y: 100,
        w: 200,
        h: 300,
    }
}

#[test]
fn confirms_after_min_hits_and_keeps_identity() {
    let mut t = Tracker::new(cfg());
    assert!(t.update(0, &[det("person", 100, 600)]).is_empty());
    assert!(t.update(200, &[det("person", 110, 700)]).is_empty());
    let c = t.update(400, &[det("person", 120, 650)]);
    assert!(
        matches!(c.first(), Some(Change::Confirmed(tr)) if tr.id == 1 && tr.max_score == 700 && tr.best_ms == 200)
    );
    let u = t.update(600, &[det("person", 130, 640)]);
    assert!(matches!(u.first(), Some(Change::Updated(tr)) if tr.id == 1));
}

#[test]
fn lost_after_max_age_only_if_confirmed() {
    let mut t = Tracker::new(cfg());
    for i in 0..3u64 {
        let _ = t.update(i.saturating_mul(200), &[det("person", 100, 600)]);
    }
    let lost = t.update(5_000, &[]);
    assert!(matches!(lost.first(), Some(Change::Lost(tr)) if tr.id == 1));
    let _ = t.update(6_000, &[det("car", 500, 600)]);
    assert!(t.update(9_000, &[]).is_empty());
}

#[test]
fn different_classes_do_not_merge() {
    let mut t = Tracker::new(TrackerConfig {
        min_hits: 1,
        ..cfg()
    });
    let c = t.update(0, &[det("person", 100, 600), det("car", 100, 600)]);
    assert_eq!(c.len(), 2);
    assert_eq!(t.active().len(), 2);
}

#[test]
fn moving_object_is_followed_with_prediction() {
    let mut t = Tracker::new(TrackerConfig {
        min_hits: 1,
        ..cfg()
    });
    let _ = t.update(0, &[det("person", 100, 600)]);
    let _ = t.update(100, &[det("person", 180, 600)]);
    let c = t.update(200, &[det("person", 260, 600)]);
    assert!(matches!(c.first(), Some(Change::Updated(tr)) if tr.id == 1));
}
