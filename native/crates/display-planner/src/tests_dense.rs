use crate::context::{Mode, Previous};
use crate::select::Reason;
use crate::tests::{cand, ctx, run};
use nuxiva_display_domain::AudienceKind;

fn many(n: usize) -> Vec<crate::Candidate> {
    (0..n)
        .map(|i| {
            let mut c = cand(&format!("k{i}"), "weather");
            c.importance = 70;
            c
        })
        .collect()
}

#[test]
fn without_capacity_the_cognitive_cap_holds() {
    let p = run(
        many(40),
        ctx(AudienceKind::Authorized, Mode::Ambient),
        Previous::default(),
        0,
    );
    assert!(p.shown.len() <= 4);
    assert!(p.explain.iter().any(|e| e.reason == Reason::Cognitive));
}

#[test]
fn device_capacity_shows_every_widget_it_can_sustain() {
    let mut context = ctx(AudienceKind::Authorized, Mode::Ambient);
    context.capacity = Some(60);
    let p = run(many(40), context, Previous::default(), 0);
    assert_eq!(p.shown.len(), 40);
    assert_eq!(p.cap, 60);
    assert!(p.shown.iter().any(|s| s.slot.is_none()));
}

#[test]
fn capacity_still_caps_beyond_what_the_device_sustains() {
    let mut context = ctx(AudienceKind::Authorized, Mode::Ambient);
    context.capacity = Some(25);
    let p = run(many(40), context, Previous::default(), 0);
    assert_eq!(p.shown.len(), 25);
    assert!(
        p.explain
            .iter()
            .filter(|e| !e.shown)
            .all(|e| e.reason == Reason::Cognitive)
    );
}

#[test]
fn capacity_below_the_mode_cap_never_shrinks_it() {
    let mut context = ctx(AudienceKind::Authorized, Mode::Ambient);
    context.capacity = Some(1);
    let p = run(many(10), context, Previous::default(), 0);
    assert_eq!(p.cap, 4);
    assert_eq!(p.shown.len(), 4);
}

#[test]
fn capacity_never_bypasses_privacy() {
    let mut context = ctx(AudienceKind::GuestOnly, Mode::Ambient);
    context.capacity = Some(200);
    let mut items = many(5);
    for c in &mut items {
        c.sensitivity = nuxiva_display_domain::Sensitivity::Personal;
    }
    let p = run(items, context, Previous::default(), 0);
    assert!(p.shown.is_empty());
}
