use crate::{
    Budget, Decision, Judgement, Ledger, Milestone, MissionError, Spec, Status, Usage, next,
};

fn spec() -> Spec {
    Spec {
        goal: "Lanciare il sito della pizzeria".into(),
        milestones: vec![
            Milestone {
                title: "Bozza".into(),
                criteria: vec!["menu completo".into()],
            },
            Milestone {
                title: "Pubblicazione".into(),
                criteria: vec!["richiesta in coda".into()],
            },
        ],
        budget: Budget {
            runs: 10,
            steps: 100,
            tokens: 50_000,
            wall_s: 3600,
        },
        threshold: 70,
        retries: 1,
    }
}

fn usage() -> Usage {
    Usage {
        runs: 1,
        steps: 5,
        tokens: 1000,
    }
}

fn verdict(score: u8, missing: &[&str]) -> Judgement {
    Judgement {
        score,
        missing: missing.iter().map(|m| (*m).to_string()).collect(),
        note: String::new(),
    }
}

#[test]
fn completes_all_milestones() {
    let mut ledger = Ledger::open(spec(), 100).expect("open");
    ledger
        .record(110, usage(), &verdict(80, &[]))
        .expect("first");
    match next(&mut ledger, 120) {
        Decision::Work(work) => {
            assert_eq!(work.milestone, 1);
            assert_eq!(work.achieved, vec!["Bozza".to_string()]);
        }
        Decision::Stop { .. } => panic!("should continue"),
    }
    ledger
        .record(130, usage(), &verdict(95, &[]))
        .expect("second");
    assert_eq!(ledger.status, Status::Done);
    assert_eq!(ledger.spent.runs, 2);
}

#[test]
fn retries_carry_feedback_then_escalate() {
    let mut ledger = Ledger::open(spec(), 0).expect("open");
    ledger
        .record(1, usage(), &verdict(40, &["menu completo"]))
        .expect("fail");
    match next(&mut ledger, 2) {
        Decision::Work(work) => {
            assert_eq!(work.attempt, 1);
            assert_eq!(work.feedback, vec!["menu completo".to_string()]);
        }
        Decision::Stop { .. } => panic!("should retry"),
    }
    ledger
        .record(3, usage(), &verdict(50, &[]))
        .expect("fail again");
    assert_eq!(ledger.status, Status::Escalated);
    assert_eq!(ledger.reason, "judge");
}

#[test]
fn budget_and_wall_clock_stop_the_mission() {
    let mut ledger = Ledger::open(spec(), 0).expect("open");
    assert!(matches!(
        next(&mut ledger, 3600),
        Decision::Stop {
            status: Status::Exhausted,
            ..
        }
    ));
    assert_eq!(ledger.reason, "wall");
    let mut ledger = Ledger::open(spec(), 0).expect("open");
    let heavy = Usage {
        runs: 1,
        steps: 1,
        tokens: 60_000,
    };
    ledger.record(1, heavy, &verdict(10, &[])).expect("record");
    assert!(matches!(
        next(&mut ledger, 2),
        Decision::Stop {
            status: Status::Exhausted,
            ..
        }
    ));
    assert_eq!(ledger.reason, "tokens");
}

#[test]
fn rejects_invalid_specs_and_closed_ledgers() {
    let mut bad = spec();
    bad.budget.wall_s = 10;
    assert_eq!(Ledger::open(bad, 0), Err(MissionError::Invalid("budget")));
    let mut bad = spec();
    bad.milestones[0].criteria.clear();
    assert_eq!(Ledger::open(bad, 0), Err(MissionError::Invalid("criteria")));
    let mut ledger = Ledger::open(spec(), 0).expect("open");
    ledger.cancel("").expect("cancel");
    assert_eq!(ledger.reason, "cancelled");
    assert_eq!(
        ledger.record(1, usage(), &verdict(90, &[])),
        Err(MissionError::State("closed"))
    );
    assert!(ledger.record(1, usage(), &verdict(101, &[])).is_err());
}

#[test]
fn tampered_ledgers_are_refused() {
    let mut ledger = Ledger::open(spec(), 0).expect("open");
    ledger.cursor = 5;
    assert_eq!(ledger.validate(), Err(MissionError::State("incoherent")));
    let mut ledger = Ledger::open(spec(), 0).expect("open");
    ledger.attempt = 9;
    assert!(ledger.validate().is_err());
}
