use std::sync::{Arc, Mutex};

use crate::tests::{ADMIN, N1, N2, N3, N4, N5, grant, linked, post_to, sign};
use crate::*;

const KEY: [u8; 32] = [9u8; 32];

fn audited(dir: &std::path::Path) -> Arc<Mutex<WebApp>> {
    let app = Arc::try_unwrap(linked(dir))
        .expect("unique")
        .into_inner()
        .expect("inner");
    let log = AuditLog::open(dir, KEY).expect("audit");
    Arc::new(Mutex::new(app.with_audit(log)))
}

fn report(app: &Arc<Mutex<WebApp>>, nonce: &str) -> serde_json::Value {
    let token = sign(5, Kind::Audit, "admin", nonce, 61_000);
    let (status, text) = post_to(app, "/link/command", None, &token);
    assert_eq!(status, 200);
    let body = text.split("\r\n\r\n").nth(1).expect("body");
    serde_json::from_str(body).expect("json")
}

#[test]
fn events_are_chained_and_listed_for_the_administrator() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = audited(dir.path());
    assert_eq!(grant(&app, "nunzio", N1), 200);
    let enter = format!("token={}", sign(5, Kind::Enter, "nunzio", N2, 61_000));
    assert_eq!(post_to(&app, "/enter", Some(ADMIN), &enter).0, 303);
    let bad = format!("token={}", sign(6, Kind::Enter, "nunzio", N3, 61_000));
    assert_eq!(post_to(&app, "/enter", Some(ADMIN), &bad).0, 401);
    let revoke = sign(5, Kind::Revoke, "nunzio", N4, 61_000);
    assert_eq!(post_to(&app, "/link/command", None, &revoke).0, 200);
    let json = report(&app, N5);
    assert_eq!(json["chain"]["valid"], true);
    let events: Vec<&str> = json["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| e["event"].as_str().expect("event"))
        .collect();
    assert_eq!(events, ["grant", "enter.ok", "enter.denied", "revoke"]);
    assert!(!json.to_string().contains("password"));
}

#[test]
fn any_edit_removal_or_reorder_breaks_the_chain() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut log = AuditLog::open(dir.path(), KEY).expect("open");
    for (i, event) in ["grant", "enter.ok", "revoke", "logout"].iter().enumerate() {
        log.record(1_000 + i as u64, event, "ana").expect("record");
    }
    assert!(log.verify().expect("verify").valid);
    let original = std::fs::read_to_string(log.path()).expect("read");
    let lines: Vec<&str> = original.lines().collect();

    let edited = original.replacen("\"ana\"", "\"eve\"", 1);
    std::fs::write(log.path(), &edited).expect("write");
    assert_eq!(log.verify().expect("v").broken_at, Some(0));

    let removed = [lines[0], lines[2], lines[3]].join("\n") + "\n";
    std::fs::write(log.path(), removed).expect("write");
    assert_eq!(log.verify().expect("v").broken_at, Some(1));

    let swapped = [lines[0], lines[2], lines[1], lines[3]].join("\n") + "\n";
    std::fs::write(log.path(), swapped).expect("write");
    assert!(!log.verify().expect("v").valid);

    let truncated = format!("{}\n{}\n", lines[0], &lines[1][..10]);
    std::fs::write(log.path(), truncated).expect("write");
    assert!(!log.verify().expect("v").valid);

    std::fs::write(log.path(), original).expect("write");
    assert!(log.verify().expect("v").valid);
}

#[test]
fn a_different_key_cannot_forge_a_valid_chain() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut log = AuditLog::open(dir.path(), KEY).expect("open");
    log.record(1, "grant", "ana").expect("record");
    let other = AuditLog::open(dir.path(), [1u8; 32]).expect("open");
    assert!(!other.verify().expect("verify").valid);
}

#[test]
fn chain_survives_restart_and_subjects_cannot_inject_lines() {
    let dir = tempfile::tempdir().expect("tmp");
    {
        let mut log = AuditLog::open(dir.path(), KEY).expect("open");
        log.record(1, "login.fail", "x\n{\"seq\":99}")
            .expect("record");
    }
    let mut log = AuditLog::open(dir.path(), KEY).expect("reopen");
    log.record(2, "login.ok", "ana").expect("record");
    let (chain, entries) = log.snapshot(10).expect("snapshot");
    assert!(chain.valid);
    assert_eq!(chain.entries, 2);
    assert_eq!(entries[0].subject, "xseq:99");
    assert_eq!(
        std::fs::read_to_string(log.path())
            .expect("r")
            .lines()
            .count(),
        2
    );
}

#[test]
fn audit_command_needs_a_valid_token_and_a_log() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = audited(dir.path());
    assert_eq!(post_to(&app, "/link/command", None, "").0, 401);
    let forged = sign(6, Kind::Audit, "admin", N1, 61_000);
    assert_eq!(post_to(&app, "/link/command", None, &forged).0, 401);
    let plain = linked(dir.path());
    let token = sign(5, Kind::Audit, "admin", N2, 61_000);
    assert_eq!(post_to(&plain, "/link/command", None, &token).0, 404);
}

#[test]
fn metrics_count_activity_without_personal_data() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = audited(dir.path());
    assert_eq!(grant(&app, "mario.rossi", N1), 200);
    let bad = format!("token={}", sign(6, Kind::Enter, "mario.rossi", N2, 61_000));
    assert_eq!(post_to(&app, "/enter", Some(ADMIN), &bad).0, 401);
    let token = sign(5, Kind::Metrics, "admin", N3, 61_000);
    let (status, text) = post_to(&app, "/link/command", None, &token);
    assert_eq!(status, 200);
    let body = text.split("\r\n\r\n").nth(1).expect("body");
    let json: serde_json::Value = serde_json::from_str(body).expect("json");
    assert_eq!(json["metrics"]["events"]["grant"], 1);
    assert_eq!(json["metrics"]["events"]["enter.denied"], 1);
    assert!(json["metrics"]["requests"].as_u64().expect("n") >= 2);
    assert_eq!(json["links"], 1);
    for needle in ["mario", "10.0.0.7", "192.168", "Nunzio"] {
        assert!(!body.contains(needle), "{needle}");
    }
    let replay = post_to(&app, "/link/command", None, &token);
    assert_eq!(replay.0, 401);
}
