use std::collections::BTreeMap;

use crate::tests::{Script, prepared};
use crate::{Approval, ApprovalGate, Call, Executor, MemoryJournal, Never, Status};

#[derive(Default)]
struct Human {
    granted: BTreeMap<String, bool>,
    asked: Vec<(String, String)>,
}

impl ApprovalGate for &mut Human {
    fn approve(&mut self, step: &str, call: &Call<'_>) -> Approval {
        self.asked.push((step.into(), call.key.into()));
        match self.granted.get(call.key) {
            Some(true) => Approval::Granted,
            Some(false) => Approval::Denied,
            None => Approval::Pending(format!("c-{step}")),
        }
    }
}

#[test]
fn a_plan_waits_for_the_human_and_resumes_without_repeating_work() {
    let (registry, plan, validated, goal) = prepared();
    let mut first = Script::default()
        .on("image.search", vec![Ok("img:1".into())])
        .on("telegram.send_photo", vec![Ok("sent".into())])
        .on("email.send", vec![Ok("sent".into())]);
    let mut human = Human::default();
    let mut exec = Executor::new(
        &registry,
        &mut first,
        &mut human,
        MemoryJournal::new(100),
        Never,
    );
    let report = exec.run(&plan, &validated, &goal, "p1").expect("run");
    let journal = exec.journal().clone();
    assert_eq!(
        report.get("tg").map(|s| &s.status),
        Some(&Status::AwaitingConsent("c-tg".into()))
    );
    assert_eq!(report.awaiting(), vec![("mail", "c-mail"), ("tg", "c-tg")]);
    assert!(report.needs_human().contains(&"tg"));
    assert!(!report.complete());
    assert!(first.calls.iter().all(|(c, _)| c == "image.search"));
    for (_, key) in &human.asked {
        human.granted.insert(key.clone(), true);
    }
    let mut second = Script::default()
        .on("telegram.send_photo", vec![Ok("sent".into())])
        .on("email.send", vec![Ok("sent".into())]);
    let mut exec = Executor::new(&registry, &mut second, &mut human, journal, Never);
    let report = exec.run(&plan, &validated, &goal, "p1").expect("resume");
    assert!(report.complete());
    assert_eq!(second.calls.len(), 2);
    assert!(second.calls.iter().all(|(c, _)| c != "image.search"));
}

#[test]
fn the_consent_is_bound_to_the_exact_arguments() {
    let (registry, plan, validated, goal) = prepared();
    let mut first = Script::default().on("image.search", vec![Ok("img:1".into())]);
    let mut human = Human::default();
    let mut exec = Executor::new(
        &registry,
        &mut first,
        &mut human,
        MemoryJournal::new(100),
        Never,
    );
    exec.run(&plan, &validated, &goal, "p1").expect("run");
    let approved: Vec<String> = human.asked.iter().map(|(_, k)| k.clone()).collect();
    for key in &approved {
        human.granted.insert(key.clone(), true);
    }
    human.asked.clear();
    let mut other = Script::default()
        .on("image.search", vec![Ok("img:2".into())])
        .on("telegram.send_photo", vec![Ok("sent".into())]);
    let mut exec = Executor::new(
        &registry,
        &mut other,
        &mut human,
        MemoryJournal::new(100),
        Never,
    );
    let report = exec.run(&plan, &validated, &goal, "p1").expect("run");
    assert!(matches!(
        report.get("tg").map(|s| &s.status),
        Some(Status::AwaitingConsent(_))
    ));
    assert!(human.asked.iter().all(|(_, k)| !approved.contains(k)));
}
