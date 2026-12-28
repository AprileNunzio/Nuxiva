use std::sync::{Arc, Mutex};

use solar_domain::testing::FixedClock;
use solar_domain::{ErrorKind, ExecMode, ProjectId, SolarResult};

use crate::*;

#[derive(Debug)]
struct Script {
    answers: Mutex<Vec<Answer>>,
    clock: Arc<FixedClock>,
    delay: u64,
    asked: Mutex<Vec<ConsentRequest>>,
}

impl ConsentPrompt for Script {
    fn ask(&self, request: &ConsentRequest) -> SolarResult<Answer> {
        self.asked.lock().expect("lock").push(request.clone());
        self.clock.advance(self.delay);
        Ok(self.answers.lock().expect("lock").remove(0))
    }
}

struct Rig {
    guard: Guard,
    prompt: Arc<Script>,
    ctx: Context,
}

fn rig(answers: Vec<Answer>, delay: u64) -> Rig {
    let clock = Arc::new(FixedClock::new(1_000_000));
    let prompt = Arc::new(Script {
        answers: Mutex::new(answers),
        clock: clock.clone(),
        delay,
        asked: Mutex::new(Vec::new()),
    });
    let guard = Guard::new(
        clock,
        prompt.clone(),
        Box::new(MemorySink::default()),
        AuditChain::default(),
    );
    let ctx = Context {
        project: ProjectId::from_bytes([1; 16]),
        mode: ExecMode::Sandbox,
        direct_until_ms: None,
        actor: Actor::User,
    };
    Rig { guard, prompt, ctx }
}

fn asked(r: &Rig) -> usize {
    r.prompt.asked.lock().expect("lock").len()
}

#[test]
fn contained_is_allowed_without_prompt() {
    let mut r = rig(vec![], 0);
    let cap = Capability::write_file("src/main.rs").expect("cap");
    let auth = r.guard.authorize(&r.ctx, &cap).expect("auth");
    assert_eq!(auth.source, Source::Policy);
    assert_eq!(asked(&r), 0);
}

#[test]
fn script_in_sandbox_is_contained_but_direct_is_files() {
    let mut r = rig(vec![Answer::Allow(Scope::Once)], 10);
    let cap = Capability::run_script(Interpreter::Python, "build.py").expect("cap");
    assert_eq!(
        r.guard.authorize(&r.ctx, &cap).expect("a").risk,
        Risk::Contained
    );
    r.ctx.mode = ExecMode::Direct;
    r.ctx.direct_until_ms = Some(2_000_000);
    let auth = r.guard.authorize(&r.ctx, &cap).expect("b");
    assert_eq!(auth.risk, Risk::Files);
    assert_eq!(auth.mode, ExecMode::Direct);
    assert_eq!(asked(&r), 1);
}

#[test]
fn expired_direct_falls_back_to_sandbox() {
    let mut r = rig(vec![], 0);
    r.ctx.mode = ExecMode::Direct;
    r.ctx.direct_until_ms = Some(5);
    let cap = Capability::run_script(Interpreter::Python, "a.py").expect("cap");
    let auth = r.guard.authorize(&r.ctx, &cap).expect("a");
    assert_eq!(auth.mode, ExecMode::Sandbox);
}

#[test]
fn personal_grant_scopes() {
    let mut r = rig(vec![Answer::Allow(Scope::Project), Answer::Deny], 100);
    let cap = Capability::net_connect("Example.com", 443).expect("cap");
    assert_eq!(
        r.guard.authorize(&r.ctx, &cap).expect("a").source,
        Source::Consent(Scope::Project)
    );
    assert_eq!(
        r.guard.authorize(&r.ctx, &cap).expect("b").source,
        Source::Grant
    );
    let other = Capability::net_connect("example.com", 80).expect("cap");
    assert!(r.guard.authorize(&r.ctx, &other).is_err());
    assert_eq!(asked(&r), 2);
}

#[test]
fn critical_never_persists_and_rejects_wide_scope() {
    let mut r = rig(
        vec![
            Answer::Allow(Scope::Project),
            Answer::Allow(Scope::Once),
            Answer::Allow(Scope::Once),
        ],
        3000,
    );
    let cap = Capability::run_shell(Shell::PowerShell, "Get-ChildItem").expect("cap");
    assert_eq!(
        r.guard.authorize(&r.ctx, &cap).expect_err("scope").key(),
        "solar.error.guard.scope"
    );
    assert!(r.guard.authorize(&r.ctx, &cap).is_ok());
    assert!(r.guard.authorize(&r.ctx, &cap).is_ok());
    assert_eq!(asked(&r), 3);
}

#[test]
fn critical_click_through_is_rejected() {
    let mut r = rig(vec![Answer::Allow(Scope::Once)], 100);
    let cap = Capability::install_package(Manager::Pip, "requests", "2.32.0").expect("cap");
    assert_eq!(
        r.guard.authorize(&r.ctx, &cap).expect_err("fast").key(),
        "solar.error.guard.too_fast"
    );
}

#[test]
fn stale_answers_are_rejected() {
    let mut r = rig(vec![Answer::Allow(Scope::Once)], 61_000);
    let cap = Capability::net_connect("example.com", 443).expect("cap");
    assert_eq!(
        r.guard.authorize(&r.ctx, &cap).expect_err("old").key(),
        "solar.error.guard.expired"
    );
}

#[test]
fn repeated_denials_stop_asking() {
    let mut r = rig(
        vec![
            Answer::Deny,
            Answer::Deny,
            Answer::Deny,
            Answer::Allow(Scope::Once),
        ],
        10,
    );
    let cap = Capability::net_connect("example.com", 443).expect("cap");
    for _ in 0..3 {
        assert_eq!(
            r.guard.authorize(&r.ctx, &cap).expect_err("deny").kind(),
            ErrorKind::Denied
        );
    }
    assert_eq!(
        r.guard.authorize(&r.ctx, &cap).expect_err("fatigue").key(),
        "solar.error.guard.fatigue"
    );
    assert_eq!(asked(&r), 3);
}

#[test]
fn external_actor_is_never_auto_allowed() {
    let mut r = rig(vec![Answer::Deny], 10);
    r.ctx.actor = Actor::External;
    let cap = Capability::read_file("a.txt").expect("cap");
    assert!(r.guard.authorize(&r.ctx, &cap).is_err());
    assert_eq!(asked(&r), 1);
}

#[test]
fn grants_are_per_project_and_revocable() {
    let mut r = rig(vec![Answer::Allow(Scope::Session), Answer::Deny], 10);
    let cap = Capability::ClipboardRead;
    r.guard.authorize(&r.ctx, &cap).expect("a");
    let mut other = r.ctx;
    other.project = ProjectId::from_bytes([2; 16]);
    assert!(r.guard.authorize(&other, &cap).is_err());
    r.guard.grants().clear_session();
    assert!(!r.guard.grants().covers(r.ctx.project, &cap.key()));
}

#[test]
fn constructors_reject_hostile_input() {
    assert!(Capability::net_connect("a b", 1).is_err());
    assert!(Capability::net_connect("-x.com", 1).is_err());
    assert!(Capability::net_connect("a..com", 1).is_err());
    assert!(Capability::install_package(Manager::Npm, "a;rm -rf", "1").is_err());
    assert!(Capability::install_package(Manager::Npm, "../x", "1").is_err());
    assert!(Capability::run_shell(Shell::Cmd, "").is_err());
    assert!(Capability::run_shell(Shell::Cmd, "a\0b").is_err());
    assert!(Capability::run_shell(Shell::Cmd, &"x".repeat(5000)).is_err());
    assert!(Capability::mcp_call("srv", "tool name").is_err());
}

#[test]
fn grants_export_import_roundtrip() {
    let mut book = GrantBook::default();
    let p = ProjectId::from_bytes([3; 16]);
    book.add(p, "k1", Scope::Project);
    book.add(p, "k2", Scope::Session);
    let mut other = GrantBook::default();
    other.import(&book.export());
    assert!(other.covers(p, "k1"));
    assert!(!other.covers(p, "k2"));
    other.revoke_project(p);
    assert!(!other.covers(p, "k1"));
}

#[test]
fn audit_chain_detects_tamper_in_memory_and_file() {
    let dir = tempfile::tempdir().expect("tmp");
    let entropy = Arc::new(solar_domain::testing::CounterEntropy::default());
    let vault = Arc::new(
        solar_vault::Vault::from_source(&solar_vault::StaticKeySource::new([4; 32]), entropy)
            .expect("v"),
    );
    let path = dir.path().join("audit.nxa");
    let clock = Arc::new(FixedClock::new(1));
    let prompt = Arc::new(Script {
        answers: Mutex::new(vec![]),
        clock: clock.clone(),
        delay: 0,
        asked: Mutex::new(vec![]),
    });
    let mut guard = Guard::new(
        clock,
        prompt,
        Box::new(FileSink::new(path.clone(), vault.clone())),
        AuditChain::default(),
    );
    let ctx = Context {
        project: ProjectId::from_bytes([1; 16]),
        mode: ExecMode::Sandbox,
        direct_until_ms: None,
        actor: Actor::Agent,
    };
    for name in ["a.txt", "b.txt", "c.txt"] {
        guard
            .authorize(&ctx, &Capability::write_file(name).expect("cap"))
            .expect("auth");
    }
    let (entries, tip) = read_file_entries(&path, &vault).expect("read");
    assert_eq!(entries.len(), 3);
    assert_ne!(tip, GENESIS);
    let mut tampered = entries.clone();
    tampered[1].outcome = Outcome::Denied;
    assert!(verify_entries(&tampered).is_err());
    tampered = entries.clone();
    tampered.remove(1);
    assert!(verify_entries(&tampered).is_err());
    let text = std::fs::read_to_string(&path).expect("raw");
    let mut lines: Vec<&str> = text.lines().collect();
    lines.swap(0, 1);
    std::fs::write(&path, lines.join("\n")).expect("w");
    assert!(read_file_entries(&path, &vault).is_err());
}
