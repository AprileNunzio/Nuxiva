use capability_registry::Registry;

use crate::tests::{Script, everything, prepared};
use crate::{Evidence, Executor, MemoryJournal, Never, Outcome, Status};

fn verifiable(mut registry: Registry, id: &str) -> Registry {
    let mut contract = registry.get(id).expect("contract").clone();
    contract.verifiable = true;
    contract.version += 1;
    registry.insert(contract).expect("insert");
    registry
}

#[test]
fn reads_count_as_verified_and_unchecked_sends_stay_unverified() {
    let (registry, plan, validated, goal) = prepared();
    let mut script = Script::default()
        .on("image.search", vec![Ok("img:1".into())])
        .with(
            "telegram.send_photo",
            vec![Ok(Outcome::new("sent", Evidence::Verified))],
        )
        .on("email.send", vec![Ok("sent".into())]);
    let mut gate = everything();
    let mut exec = Executor::new(
        &registry,
        &mut script,
        &mut gate,
        MemoryJournal::new(100),
        Never,
    );
    let report = exec.run(&plan, &validated, &goal, "p1").expect("run");
    assert!(report.complete());
    assert_eq!(
        report.get("find").map(|s| s.evidence),
        Some(Evidence::Verified)
    );
    assert_eq!(report.unverified(), vec!["mail", "tg"]);
}

#[test]
fn a_verifiable_send_is_verified_only_when_the_check_says_so() {
    let (registry, plan, validated, goal) = prepared();
    let registry = verifiable(registry, "telegram.send_photo");
    let mut script = Script::default()
        .on("image.search", vec![Ok("img:1".into())])
        .with(
            "telegram.send_photo",
            vec![Ok(Outcome::new("sent", Evidence::Verified))],
        )
        .on("email.send", vec![Ok("sent".into())]);
    let mut gate = everything();
    let mut exec = Executor::new(
        &registry,
        &mut script,
        &mut gate,
        MemoryJournal::new(100),
        Never,
    );
    let report = exec.run(&plan, &validated, &goal, "p1").expect("run");
    assert_eq!(
        report.get("tg").map(|s| s.evidence),
        Some(Evidence::Verified)
    );
    assert_eq!(report.unverified(), vec!["mail"]);
}

#[test]
fn a_contradicted_step_blocks_dependents_and_is_never_repeated_on_resume() {
    let (registry, plan, validated, goal) = prepared();
    let mut first = Script::default().with(
        "image.search",
        vec![Ok(Outcome::new("", Evidence::Contradicted))],
    );
    let mut gate = everything();
    let mut exec = Executor::new(
        &registry,
        &mut first,
        &mut gate,
        MemoryJournal::new(100),
        Never,
    );
    let report = exec.run(&plan, &validated, &goal, "p1").expect("run");
    assert_eq!(
        report.get("find").map(|s| &s.status),
        Some(&Status::Contradicted)
    );
    assert_eq!(report.get("tg").map(|s| &s.status), Some(&Status::Skipped));
    assert!(!report.complete());
    assert!(report.needs_human().contains(&"find"));
    let journal = exec.journal().clone();
    let mut second = Script::default();
    let mut gate = everything();
    let mut exec = Executor::new(&registry, &mut second, &mut gate, journal, Never);
    let again = exec.run(&plan, &validated, &goal, "p1").expect("resume");
    assert_eq!(
        again.get("find").map(|s| &s.status),
        Some(&Status::Contradicted)
    );
    assert!(second.calls.is_empty());
}

#[test]
fn evidence_keys_round_trip_and_unknown_ones_are_refused() {
    for evidence in [
        Evidence::Verified,
        Evidence::Unverified,
        Evidence::Contradicted,
    ] {
        assert_eq!(Evidence::parse(evidence.key()), Some(evidence));
    }
    assert_eq!(Evidence::parse("done"), None);
    assert_eq!(Evidence::default(), Evidence::Unverified);
}
