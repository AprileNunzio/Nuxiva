use std::collections::BTreeSet;

use nuxiva_nvr_core::{Segment, Tier};

use crate::*;

fn ev(id: &str, label: &str, end: u64, pinned: bool) -> EventRef {
    EventRef {
        id: id.to_owned(),
        label: label.to_owned(),
        end_ms: end,
        pinned,
    }
}

#[test]
fn label_rules_override_default_and_pinned_survive() {
    let events = [
        ev("a", "person", 0, false),
        ev("b", "animal", 0, false),
        ev("c", "person", 0, true),
    ];
    let rules = [LabelRule {
        label: "person".to_owned(),
        keep_ms: 1_000_000,
    }];
    let gone = expired_events(&events, &rules, 1_000, 500_000);
    assert_eq!(gone, vec!["b".to_owned()]);
}

fn seg(id: &str, start: u64, tier: Tier) -> Segment {
    Segment {
        id: id.to_owned(),
        camera: "cam".to_owned(),
        start_ms: start,
        duration_ms: 1_000,
        bytes: 1,
        tier,
        audio: false,
        video: true,
    }
}

#[test]
fn tier_plan_skips_pinned_and_done() {
    let segs = [
        seg("old", 0, Tier::Continuous),
        seg("mid", 90_000, Tier::Continuous),
        seg("pin", 0, Tier::Pinned),
        seg("new", 199_000, Tier::Continuous),
    ];
    let mut done = BTreeSet::new();
    done.insert("mid".to_owned());
    let p = plan_tiers(
        &segs,
        &done,
        &TierPolicy {
            downgrade_after_ms: 50_000,
            cold_after_ms: 150_000,
        },
        200_000,
    );
    assert_eq!(p.to_cold.len(), 1);
    assert!(p.downgrade.is_empty());
}
