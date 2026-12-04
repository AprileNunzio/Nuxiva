use reason_exec::{Evidence, Report, Status, StepReport};

use crate::{Attempt, Decision, Kind, MAX_REPLANS, Reason, Tracker, from_report, kind_of};

fn attempt(cap: &str, keys: &[&str], kind: Kind) -> Attempt {
    Attempt::new(cap, keys, kind).expect("attempt")
}

#[test]
fn fingerprint_ignores_order_and_duplicates_but_not_shape() {
    let base = attempt("mail.send", &["to", "body"], Kind::Failed);
    let reordered = attempt("mail.send", &["body", "to", "to"], Kind::Failed);
    let fewer = attempt("mail.send", &["to"], Kind::Failed);
    let other_kind = attempt("mail.send", &["to", "body"], Kind::Missing);
    let other_cap = attempt("mail.draft", &["to", "body"], Kind::Failed);
    assert_eq!(base.fingerprint(), reordered.fingerprint());
    assert_ne!(base.fingerprint(), fewer.fingerprint());
    assert_ne!(base.fingerprint(), other_kind.fingerprint());
    assert_ne!(base.fingerprint(), other_cap.fingerprint());
}

#[test]
fn invalid_attempts_are_refused() {
    assert!(Attempt::new("", &[], Kind::Failed).is_err());
    assert!(Attempt::new("Bad", &[], Kind::Failed).is_err());
    assert!(Attempt::new("a", &["UP"], Kind::Failed).is_err());
    let many: Vec<String> = (0..17).map(|i| format!("k{i}")).collect();
    let refs: Vec<&str> = many.iter().map(String::as_str).collect();
    assert!(Attempt::new("a", &refs, Kind::Failed).is_err());
}

#[test]
fn nothing_failed_means_no_decision() {
    assert_eq!(Tracker::new().observe(&[]), None);
}

#[test]
fn unknown_outcomes_go_to_the_human() {
    for kind in [Kind::Contradicted, Kind::Indeterminate] {
        let mut tracker = Tracker::new();
        assert_eq!(
            tracker.observe(&[attempt("a", &[], kind)]),
            Some(Decision::Escalate(Reason::NeedsHuman))
        );
        assert_eq!(tracker.replans(), 0);
    }
}

#[test]
fn first_failure_replans_without_exclusion() {
    let mut tracker = Tracker::new();
    assert_eq!(
        tracker.observe(&[attempt("a", &["x"], Kind::Failed)]),
        Some(Decision::Replan { exclude: vec![] })
    );
}

#[test]
fn same_idea_twice_excludes_then_third_time_escalates() {
    let mut tracker = Tracker::new();
    let same = attempt("a", &["x"], Kind::Failed);
    assert!(matches!(
        tracker.observe(std::slice::from_ref(&same)),
        Some(Decision::Replan { .. })
    ));
    assert_eq!(
        tracker.observe(std::slice::from_ref(&same)),
        Some(Decision::Replan {
            exclude: vec!["a".to_owned()]
        })
    );
    assert_eq!(
        tracker.observe(&[same]),
        Some(Decision::Stop(Reason::Budget))
    );
}

#[test]
fn repeat_beyond_family_limit_escalates_before_budget() {
    let mut tracker =
        Tracker::from_json("{\"replans\":0,\"seen\":{},\"excluded\":[]}").expect("state");
    let same = attempt("a", &["x"], Kind::Failed);
    let batch = [same.clone(), same.clone(), same];
    assert_eq!(
        tracker.observe(&batch),
        Some(Decision::Escalate(Reason::Repeat))
    );
}

#[test]
fn budget_caps_replans() {
    let mut tracker = Tracker::new();
    for i in 0..MAX_REPLANS {
        let cap = format!("cap{i}");
        assert!(matches!(
            tracker.observe(&[attempt(&cap, &[], Kind::Failed)]),
            Some(Decision::Replan { .. })
        ));
    }
    assert_eq!(
        tracker.observe(&[attempt("other", &[], Kind::Failed)]),
        Some(Decision::Stop(Reason::Budget))
    );
}

#[test]
fn state_roundtrips_and_rejects_garbage() {
    let mut tracker = Tracker::new();
    tracker.observe(&[attempt("a", &["x"], Kind::Failed)]);
    let text = tracker.to_json().expect("json");
    assert_eq!(Tracker::from_json(&text).expect("back"), tracker);
    assert!(Tracker::from_json("{\"replans\":9,\"seen\":{},\"excluded\":[]}").is_err());
    assert!(Tracker::from_json("{\"replans\":0,\"seen\":{},\"excluded\":[],\"x\":1}").is_err());
    assert!(Tracker::from_json(&" ".repeat(crate::MAX_STATE_BYTES + 1)).is_err());
}

#[test]
fn report_conversion_uses_plan_description() {
    let report = Report {
        steps: vec![
            StepReport {
                step: "s1".to_owned(),
                status: Status::Done("ok".to_owned()),
                attempts: 1,
                evidence: Evidence::Verified,
            },
            StepReport {
                step: "s2".to_owned(),
                status: Status::Failed,
                attempts: 3,
                evidence: Evidence::Unverified,
            },
        ],
    };
    let attempts = from_report(&report, |step| {
        (step == "s2").then(|| ("mail.send".to_owned(), vec!["to".to_owned()]))
    })
    .expect("attempts");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].kind, Kind::Failed);
    assert!(from_report(&report, |_| None).is_err());
    assert_eq!(kind_of(&Status::Skipped), None);
}
