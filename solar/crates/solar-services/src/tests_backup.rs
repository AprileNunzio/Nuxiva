use std::sync::{Arc, Mutex};

use crate::tests::{ADMIN, N1, N2, N3, N4, N5, grant, linked, post_to, sign};
use crate::*;

fn keys() -> ServiceKeys {
    ServiceKeys::derive(spec_of(ServiceId::Solar), &[7u8; 32])
}

fn app(dir: &std::path::Path) -> Arc<Mutex<WebApp>> {
    let base = Arc::try_unwrap(linked(dir))
        .expect("unique")
        .into_inner()
        .expect("inner");
    let log = AuditLog::open(dir, keys().audit).expect("audit");
    let web = base
        .with_audit(log)
        .with_backup(dir.to_path_buf(), &keys())
        .expect("backup");
    Arc::new(Mutex::new(web))
}

fn command(
    app: &Arc<Mutex<WebApp>>,
    kind: Kind,
    uid: &str,
    nonce: &str,
) -> (u16, serde_json::Value) {
    let token = sign(5, kind, uid, nonce, 61_000);
    let (status, text) = post_to(app, "/link/command", None, &token);
    let body = text.split("\r\n\r\n").nth(1).unwrap_or_default();
    (
        status,
        serde_json::from_str(body).unwrap_or(serde_json::Value::Null),
    )
}

fn enters(app: &Arc<Mutex<WebApp>>, uid: &str, nonce: &str) -> u16 {
    let body = format!("token={}", sign(5, Kind::Enter, uid, nonce, 61_000));
    post_to(app, "/enter", Some(ADMIN), &body).0
}

const N6: &str = "00112233445566778899aabbccddee06";
const N7: &str = "00112233445566778899aabbccddee07";
const N8: &str = "00112233445566778899aabbccddee08";
const N9: &str = "00112233445566778899aabbccddee09";

#[test]
fn backup_is_encrypted_and_restore_brings_back_the_exact_state() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = app(dir.path());
    assert_eq!(grant(&app, "nunzio", N1), 200);
    let (status, made) = command(&app, Kind::Backup, "admin", N2);
    assert_eq!(status, 200);
    let name = made["created"].as_str().expect("name").to_owned();
    let raw = std::fs::read(dir.path().join("backups").join(format!("{name}.nsb"))).expect("file");
    let text = String::from_utf8_lossy(&raw);
    assert!(!text.contains("nunzio") && !text.contains("grant"));

    let revoke = sign(5, Kind::Revoke, "nunzio", N3, 61_000);
    assert_eq!(post_to(&app, "/link/command", None, &revoke).0, 200);
    assert_eq!(enters(&app, "nunzio", N4), 401);

    let (status, proof) = command(&app, Kind::Verify, &name, N5);
    assert_eq!(status, 200);
    assert_eq!(proof["proof"]["chain"]["valid"], true);

    let (status, done) = command(&app, Kind::Restore, &name, N6);
    assert_eq!(status, 200);
    assert!(done["safety"].as_str().is_some());
    assert_eq!(enters(&app, "nunzio", N7), 303);

    let audit = sign(5, Kind::Audit, "admin", N8, 61_000);
    let (_, text) = post_to(&app, "/link/command", None, &audit);
    let body = text.split("\r\n\r\n").nth(1).expect("body");
    let json: serde_json::Value = serde_json::from_str(body).expect("json");
    assert_eq!(json["chain"]["valid"], true);
    let events = json["entries"].to_string();
    assert!(events.contains("backup.restore") && events.contains("backup.create"));
}

#[test]
fn tampered_or_foreign_backups_are_refused_and_nothing_changes() {
    let dir = tempfile::tempdir().expect("tmp");
    let app = app(dir.path());
    assert_eq!(grant(&app, "nunzio", N1), 200);
    let (_, made) = command(&app, Kind::Backup, "admin", N2);
    let name = made["created"].as_str().expect("name").to_owned();
    let path = dir.path().join("backups").join(format!("{name}.nsb"));
    let mut bytes = std::fs::read(&path).expect("read");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(&path, &bytes).expect("write");
    assert_eq!(command(&app, Kind::Verify, &name, N3).0, 422);
    assert_eq!(command(&app, Kind::Restore, &name, N4).0, 422);
    assert_eq!(enters(&app, "nunzio", N5), 303);
    assert_eq!(command(&app, Kind::Restore, "b9999999999999-00", N6).0, 404);
    assert_eq!(command(&app, Kind::Restore, "bxyz", N7).0, 400);
    assert_eq!(command(&app, Kind::Verify, "x", N8).0, 400);
    let plain = linked(dir.path());
    assert_eq!(
        post_to(
            &plain,
            "/link/command",
            None,
            &sign(5, Kind::Backup, "admin", N9, 61_000)
        )
        .0,
        404
    );
}

#[test]
fn only_the_last_ten_backups_are_kept() {
    let dir = tempfile::tempdir().expect("tmp");
    let backups = Backups::new(
        dir.path().to_path_buf(),
        [1u8; 32],
        [2u8; 32],
        Arc::new(solar_domain::testing::CounterEntropy::default()),
    )
    .expect("backups");
    for t in 0..13u64 {
        backups.create(1_000 + t).expect("create");
    }
    let all = backups.list().expect("list");
    assert_eq!(all.len(), 10);
    assert!(all[0].contains("1003"));
}
