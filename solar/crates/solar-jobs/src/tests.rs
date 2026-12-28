use std::sync::{Arc, Mutex};

use solar_domain::testing::{CounterEntropy, FixedClock};
use solar_domain::{Label, ProjectId};
use solar_vault::{StaticKeySource, Vault};

use crate::*;

fn spec(project: u8, class: Class, effects: bool) -> JobSpec {
    JobSpec {
        project: ProjectId::from_bytes([project; 16]),
        title: Label::parse("job").expect("label"),
        class,
        payload: Payload::Plan {
            plan: "p".to_owned(),
        },
        deadline_ms: None,
        has_effects: effects,
    }
}

fn engine() -> (Engine, Arc<FixedClock>) {
    let clock = Arc::new(FixedClock::new(1000));
    let engine = Engine::recover(
        Box::new(MemoryJournal::default()),
        clock.clone(),
        Arc::new(CounterEntropy::default()),
    )
    .expect("engine");
    (engine, clock)
}

struct Quiet(Mutex<Vec<JobState>>);

impl Notifier for Quiet {
    fn finished(&self, record: &JobRecord) {
        self.0.lock().expect("lock").push(record.state);
    }
}

struct Ok1;

impl Runner for Ok1 {
    fn run(&self, _: &JobRecord) -> Result<String, String> {
        Ok("fatto".to_owned())
    }
}

struct Bad;

impl Runner for Bad {
    fn run(&self, _: &JobRecord) -> Result<String, String> {
        Err("solar.error.test".to_owned())
    }
}

#[test]
fn priority_and_limits() {
    let (mut e, clock) = engine();
    e.limits.max_running = 3;
    e.limits.max_running_per_project = 1;
    let night = e.submit(spec(1, Class::Night, false)).expect("a");
    clock.advance(1);
    let inter = e.submit(spec(2, Class::Interactive, false)).expect("b");
    clock.advance(1);
    let same_project = e.submit(spec(2, Class::Normal, false)).expect("c");
    assert_eq!(e.claim_next().expect("n"), Some(inter));
    assert_eq!(e.claim_next().expect("n"), Some(night));
    assert_eq!(e.claim_next().expect("n"), None);
    e.finish(inter, Ok("x".to_owned())).expect("f");
    assert_eq!(e.claim_next().expect("n"), Some(same_project));
    e.limits.max_running = 1;
    assert_eq!(e.claim_next().expect("n"), None);
}

#[test]
fn night_class_can_be_disabled() {
    let (mut e, _) = engine();
    e.limits.night_allowed = false;
    e.submit(spec(1, Class::Night, false)).expect("a");
    assert_eq!(e.claim_next().expect("n"), None);
}

#[test]
fn state_machine_rejects_bad_transitions() {
    let (mut e, _) = engine();
    let job = e.submit(spec(1, Class::Normal, false)).expect("a");
    assert!(e.finish(job, Ok("x".to_owned())).is_err());
    assert!(e.consent_given(job).is_err());
    e.claim_next().expect("c");
    e.needs_consent(job).expect("nc");
    assert_eq!(e.get(job).expect("g").state, JobState::WaitingConsent);
    e.consent_given(job).expect("cg");
    e.finish(job, Err("solar.error.x")).expect("f");
    assert_eq!(
        e.get(job).expect("g").error_key.as_deref(),
        Some("solar.error.x")
    );
    assert!(e.cancel(job).is_err());
    assert!(e.cancel(solar_domain::JobId::from_bytes([9; 16])).is_err());
}

#[test]
fn deadlines_expire_jobs() {
    let (mut e, clock) = engine();
    let mut s = spec(1, Class::Normal, false);
    s.deadline_ms = Some(1500);
    let job = e.submit(s).expect("a");
    clock.advance(600);
    assert_eq!(e.claim_next().expect("n"), None);
    assert_eq!(e.get(job).expect("g").state, JobState::Expired);
}

#[test]
fn restart_pauses_running_and_guards_effects() {
    let dir = tempfile::tempdir().expect("tmp");
    let entropy = Arc::new(CounterEntropy::default());
    let vault =
        Arc::new(Vault::from_source(&StaticKeySource::new([3; 32]), entropy.clone()).expect("v"));
    let path = dir.path().join("journal.nxj");
    let clock = Arc::new(FixedClock::new(10));
    let (safe, risky) = {
        let mut e = Engine::recover(
            Box::new(FileJournal::new(path.clone(), vault.clone())),
            clock.clone(),
            entropy.clone(),
        )
        .expect("e");
        let safe = e.submit(spec(1, Class::Normal, false)).expect("a");
        let risky = e.submit(spec(1, Class::Normal, true)).expect("b");
        e.claim_next().expect("c");
        e.claim_next().expect("c");
        (safe, risky)
    };
    let mut e = Engine::recover(
        Box::new(FileJournal::new(path.clone(), vault.clone())),
        clock,
        entropy,
    )
    .expect("again");
    assert_eq!(e.get(safe).expect("g").state, JobState::Paused);
    assert_eq!(e.get(safe).expect("g").reason, Some(Reason::Restart));
    e.resume(safe).expect("resume safe");
    assert_eq!(
        e.resume(risky).expect_err("needs confirmation").key(),
        "solar.error.jobs.resume_needs_confirmation"
    );
    e.resume_confirmed(risky).expect("confirmed");
    assert_eq!(e.list(None).len(), 2);
}

#[test]
fn journal_tamper_is_detected() {
    let dir = tempfile::tempdir().expect("tmp");
    let entropy = Arc::new(CounterEntropy::default());
    let vault =
        Arc::new(Vault::from_source(&StaticKeySource::new([3; 32]), entropy.clone()).expect("v"));
    let path = dir.path().join("journal.nxj");
    let clock = Arc::new(FixedClock::new(10));
    {
        let mut e = Engine::recover(
            Box::new(FileJournal::new(path.clone(), vault.clone())),
            clock.clone(),
            entropy.clone(),
        )
        .expect("e");
        e.submit(spec(1, Class::Normal, false)).expect("a");
        e.submit(spec(1, Class::Normal, false)).expect("b");
    }
    let text = std::fs::read_to_string(&path).expect("r");
    let lines: Vec<&str> = text.lines().collect();
    std::fs::write(&path, format!("{}\n{}\n", lines[1], lines[0])).expect("w");
    assert!(
        Engine::recover(
            Box::new(FileJournal::new(path.clone(), vault.clone())),
            clock.clone(),
            entropy.clone()
        )
        .is_err()
    );
    std::fs::write(&path, "zz\n").expect("w");
    assert!(Engine::recover(Box::new(FileJournal::new(path, vault)), clock, entropy).is_err());
}

#[test]
fn runner_outcomes_and_cancellation() {
    let (e, _) = engine();
    let engine = Arc::new(Mutex::new(e));
    let notes = Quiet(Mutex::new(Vec::new()));
    let a = engine
        .lock()
        .expect("l")
        .submit(spec(1, Class::Normal, false))
        .expect("a");
    let b = engine
        .lock()
        .expect("l")
        .submit(spec(1, Class::Normal, false))
        .expect("b");
    assert_eq!(run_next(&engine, &Ok1, &notes).expect("r"), Some(a));
    assert_eq!(run_next(&engine, &Bad, &notes).expect("r"), Some(b));
    assert_eq!(run_next(&engine, &Ok1, &notes).expect("r"), None);
    assert_eq!(
        *notes.0.lock().expect("l"),
        vec![JobState::Succeeded, JobState::Failed]
    );
    let c = engine
        .lock()
        .expect("l")
        .submit(spec(1, Class::Normal, false))
        .expect("c");
    engine.lock().expect("l").cancel(c).expect("cancel");
    assert_eq!(run_next(&engine, &Ok1, &notes).expect("r"), None);
}
