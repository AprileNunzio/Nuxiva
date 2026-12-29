use serde_json::Value;

use crate::apps;
use crate::audit_store;
use crate::auth_ext::{AuthExt, FRESH_MS};
use crate::ext_tests::{admin_setup, call, request};

fn json(body: &str) -> Value {
    serde_json::from_str(body).expect("json")
}

fn create_user(ext: &mut AuthExt, admin: &str, name: &str, now: u64) -> String {
    let body = format!(r#"{{"name":"{name}","role":"user"}}"#);
    let reply = call(
        ext,
        &request("POST", "/api/users", &body),
        Some(admin),
        "ip",
        now,
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
    json(&reply.body)["id"].as_str().expect("id").to_owned()
}

fn grant(ext: &mut AuthExt, admin: &str, user: &str, perms: &[&str], now: u64) {
    let body = serde_json::json!({ "id": user, "permissions": perms }).to_string();
    let reply = call(
        ext,
        &request("POST", "/api/users/permissions", &body),
        Some(admin),
        "ip",
        now,
    );
    assert_eq!(reply.status, 200, "{}", reply.body);
}

#[test]
fn audit_records_sensitive_actions_and_verifies() {
    let (mut ext, admin) = admin_setup();
    let user = create_user(&mut ext, &admin, "Maria", 10);
    let stop = r#"{"id":"solar.widgets"}"#;
    call(
        &mut ext,
        &request("POST", "/api/apps/stop", stop),
        Some(&admin),
        "ip",
        11,
    );
    call(
        &mut ext,
        &request(
            "POST",
            "/api/users/delete",
            &format!(r#"{{"id":"{user}"}}"#),
        ),
        Some(&admin),
        "ip",
        12,
    );
    let view = call(
        &mut ext,
        &request("GET", "/api/audit", ""),
        Some(&admin),
        "ip",
        13,
    );
    let value = json(&view.body);
    assert_eq!(value["verdict"]["ok"], true);
    let actions: Vec<&str> = value["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| e["action"].as_str().expect("action"))
        .collect();
    assert_eq!(actions, ["user.create", "app.stop", "user.delete"]);
    assert!(!view.body.contains("Maria"));
}

#[test]
fn tampering_with_the_audit_file_is_detected_after_reload() {
    let (mut ext, admin) = admin_setup();
    create_user(&mut ext, &admin, "Maria", 10);
    create_user(&mut ext, &admin, "Luca", 11);
    let path = ext.state_dir.join("audit.log");
    let text = std::fs::read_to_string(&path).expect("log");
    std::fs::write(&path, text.replacen("user.create", "user.delete", 1)).expect("tamper");
    let reopened =
        audit_store::AuditLog::open(&ext.state_dir, &crate::ext_tests::entropy()).expect("open");
    let verdict = reopened.verdict();
    assert!(!verdict.ok);
    assert_eq!(verdict.broken_at, Some(0));
}

#[test]
fn sensitive_actions_need_recent_reauthentication() {
    let (mut ext, admin) = admin_setup();
    let body = r#"{"name":"Late","role":"user"}"#;
    let stale = FRESH_MS + 1;
    let denied = call(
        &mut ext,
        &request("POST", "/api/users", body),
        Some(&admin),
        "ip",
        stale,
    );
    assert_eq!(denied.status, 403);
    assert!(denied.body.contains("solar.error.reauth"));
    let read = call(
        &mut ext,
        &request("GET", "/api/users", ""),
        Some(&admin),
        "ip",
        stale,
    );
    assert_eq!(read.status, 200);
    ext.mark_fresh(&admin, stale);
    let allowed = call(
        &mut ext,
        &request("POST", "/api/users", body),
        Some(&admin),
        "ip",
        stale + 1,
    );
    assert_eq!(allowed.status, 200);
    let apps = call(
        &mut ext,
        &request("POST", "/api/apps/stop", r#"{"id":"solar.nodes"}"#),
        Some(&admin),
        "ip",
        stale + FRESH_MS + 5,
    );
    assert!(apps.body.contains("solar.error.reauth"));
}

#[test]
fn granular_permissions_do_not_allow_escalation() {
    let (mut ext, admin) = admin_setup();
    let helper = create_user(&mut ext, &admin, "Helper", 1);
    assert_eq!(
        call(
            &mut ext,
            &request("GET", "/api/audit", ""),
            Some(&helper),
            "ip",
            2
        )
        .status,
        403
    );
    grant(
        &mut ext,
        &admin,
        &helper,
        &["users.manage", "audit.read", "apps.control:solar.widgets"],
        3,
    );
    ext.mark_fresh(&helper, 3);
    assert_eq!(
        call(
            &mut ext,
            &request("GET", "/api/audit", ""),
            Some(&helper),
            "ip",
            4
        )
        .status,
        200
    );
    assert_eq!(
        call(
            &mut ext,
            &request("GET", "/api/metrics", ""),
            Some(&helper),
            "ip",
            4
        )
        .status,
        403
    );
    let widgets = r#"{"id":"solar.widgets"}"#;
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/apps/stop", widgets),
            Some(&helper),
            "ip",
            5
        )
        .status,
        200
    );
    let nodes = r#"{"id":"solar.nodes"}"#;
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/apps/stop", nodes),
            Some(&helper),
            "ip",
            6
        )
        .status,
        403
    );
}

#[test]
fn delegated_managers_cannot_create_admins_or_edit_permissions() {
    let (mut ext, admin) = admin_setup();
    let helper = create_user(&mut ext, &admin, "Helper", 1);
    grant(&mut ext, &admin, &helper, &["users.manage"], 3);
    ext.mark_fresh(&helper, 3);
    let make_admin = r#"{"name":"Boss","role":"admin"}"#;
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/users", make_admin),
            Some(&helper),
            "ip",
            7
        )
        .status,
        403
    );
    let delete_admin = format!(r#"{{"id":"{admin}"}}"#);
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/users/delete", &delete_admin),
            Some(&helper),
            "ip",
            8
        )
        .status,
        403
    );
    let self_grant = format!(r#"{{"id":"{helper}","permissions":["backup.run"]}}"#);
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/users/permissions", &self_grant),
            Some(&helper),
            "ip",
            9
        )
        .status,
        403
    );
    let bogus = format!(r#"{{"id":"{helper}","permissions":["root.all"]}}"#);
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/users/permissions", &bogus),
            Some(&admin),
            "ip",
            10
        )
        .status,
        400
    );
}

#[test]
fn backup_is_encrypted_and_restores_destroyed_state() {
    let (mut ext, admin) = admin_setup();
    let maria = create_user(&mut ext, &admin, "Maria", 1);
    ext.persist().expect("persist");
    let created = call(
        &mut ext,
        &request("POST", "/api/backups/create", ""),
        Some(&admin),
        "ip",
        2,
    );
    assert_eq!(created.status, 200, "{}", created.body);
    let value = json(&created.body);
    let (name, key) = (
        value["name"].as_str().expect("n").to_owned(),
        value["recovery_key"].as_str().expect("k").to_owned(),
    );
    let stored = std::fs::read(ext.state_dir.join("backups").join(&name)).expect("file");
    assert!(!String::from_utf8_lossy(&stored).contains("Maria"));
    let gone = format!(r#"{{"id":"{maria}"}}"#);
    call(
        &mut ext,
        &request("POST", "/api/users/delete", &gone),
        Some(&admin),
        "ip",
        3,
    );
    std::fs::remove_file(ext.state_dir.join("accounts.json")).expect("destroy");
    assert!(ext.accounts.get(&maria).is_none());
    let wrong = serde_json::json!({ "name": name, "key": "00".repeat(32) }).to_string();
    let bad = call(
        &mut ext,
        &request("POST", "/api/backups/restore", &wrong),
        Some(&admin),
        "ip",
        4,
    );
    assert_ne!(bad.status, 200);
    assert!(ext.accounts.get(&maria).is_none());
    let right = serde_json::json!({ "name": name, "key": key }).to_string();
    let restored = call(
        &mut ext,
        &request("POST", "/api/backups/restore", &right),
        Some(&admin),
        "ip",
        5,
    );
    assert_eq!(restored.status, 200, "{}", restored.body);
    assert!(ext.accounts.get(&maria).is_some());
    assert!(ext.state_dir.join("accounts.json").exists());
    let traversal = r#"{"name":"../accounts.json","key":"00"}"#;
    assert_ne!(
        call(
            &mut ext,
            &request("POST", "/api/backups/restore", traversal),
            Some(&admin),
            "ip",
            6
        )
        .status,
        200
    );
}

#[test]
fn app_states_survive_a_restart() {
    let (mut ext, admin) = admin_setup();
    call(
        &mut ext,
        &request("POST", "/api/apps/stop", r#"{"id":"solar.memory"}"#),
        Some(&admin),
        "ip",
        1,
    );
    let fresh = apps::boot(&crate::ext_tests::entropy()).expect("boot");
    assert!(apps::lock(&fresh).is_running("solar.memory"));
    apps::load(&ext.state_dir, &fresh).expect("load");
    assert!(!apps::lock(&fresh).is_running("solar.memory"));
    assert!(apps::lock(&fresh).is_running("solar.console"));
}

#[test]
fn tls_rotation_is_admin_only_audited_and_reported() {
    let (mut ext, admin) = admin_setup();
    let user = create_user(&mut ext, &admin, "Sara", 1);
    ext.mark_fresh(&user, 1);
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/tls/rotate", ""),
            Some(&user),
            "ip",
            2
        )
        .status,
        403
    );
    let before = call(
        &mut ext,
        &request("GET", "/api/tls", ""),
        Some(&admin),
        "ip",
        2,
    );
    assert_eq!(json(&before.body)["generation"], 0);
    let rotated = call(
        &mut ext,
        &request("POST", "/api/tls/rotate", ""),
        Some(&admin),
        "ip",
        3,
    );
    assert_eq!(rotated.status, 200, "{}", rotated.body);
    assert_eq!(json(&rotated.body)["generation"], 1);
    let log = call(
        &mut ext,
        &request("GET", "/api/audit", ""),
        Some(&admin),
        "ip",
        4,
    );
    assert!(log.body.contains("tls.rotate"));
}

#[test]
fn metrics_count_requests_by_class_without_personal_data() {
    let (mut ext, admin) = admin_setup();
    ext.services.metrics.observe(200, 3);
    ext.services.metrics.observe(404, 30);
    ext.services.metrics.observe(500, 3000);
    let reply = call(
        &mut ext,
        &request("GET", "/api/metrics", ""),
        Some(&admin),
        "ip",
        5000,
    );
    let value = json(&reply.body);
    assert_eq!(value["requests"], 3);
    assert_eq!(value["status"]["client_error"], 1);
    assert_eq!(value["status"]["server_error"], 1);
    let line = crate::metrics::access_line(
        1,
        b"GET /api/x?token=secret HTTP/1.1\r\nX-Session: abc\r\n",
        200,
        4,
    );
    assert!(!line.contains("secret") && !line.contains("abc"));
    assert!(line.contains("/api/x"));
}
