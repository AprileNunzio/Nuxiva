use core::sync::atomic::{AtomicU8, Ordering};
use std::path::PathBuf;

use solar_accounts::{Accounts, Role};
use solar_console::{ApiExtension, ApiReply, Request};
use solar_domain::{Entropy, SolarResult};
use solar_webauthn::{RelyingParty, WebAuthn};

use crate::apps;
use crate::audit_store::AuditLog;
use crate::auth_ext::AuthExt;
use crate::metrics::Metrics;
use crate::services::Services;
use crate::tls::CertStore;

#[derive(Debug)]
pub(crate) struct Counter(AtomicU8);

impl Counter {
    pub(crate) fn new(start: u8) -> Self {
        Self(AtomicU8::new(start))
    }
}

impl Entropy for Counter {
    fn fill(&self, buf: &mut [u8]) -> SolarResult<()> {
        buf.fill(self.0.fetch_add(1, Ordering::SeqCst).wrapping_add(1));
        Ok(())
    }
}

pub(crate) fn entropy() -> Counter {
    Counter(AtomicU8::new(0))
}

static SEQ: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

pub(crate) fn scratch() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seq = SEQ.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("solar-ext-{}-{nanos}-{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

fn ext(accounts: Accounts) -> AuthExt {
    let rp = RelyingParty {
        id: "localhost".to_owned(),
        origin: "https://localhost:8181".to_owned(),
        name: "Solar".to_owned(),
    };
    let dir = scratch();
    let names = vec!["localhost".to_owned()];
    let services = Services {
        audit: std::sync::Arc::new(std::sync::Mutex::new(
            AuditLog::open(&dir, &entropy()).expect("audit"),
        )),
        metrics: std::sync::Arc::new(Metrics::new(0)),
        certs: CertStore::open(&dir, &names, 0).expect("certs"),
    };
    AuthExt::new(
        WebAuthn::new(rp, Vec::new()),
        accounts,
        std::sync::Arc::new(Counter(AtomicU8::new(100))),
        dir,
        apps::boot(&entropy()).expect("apps"),
        services,
        0,
    )
}

pub(crate) fn request(method: &str, path: &str, body: &str) -> Request {
    Request {
        method: method.to_owned(),
        path: path.to_owned(),
        origin: None,
        csrf: None,
        session: None,
        invite: None,
        body: body.as_bytes().to_vec(),
    }
}

pub(crate) fn call(
    ext: &mut AuthExt,
    req: &Request,
    user: Option<&str>,
    peer: &str,
    now: u64,
) -> ApiReply {
    ext.handle(req, user, peer, now).expect("routed")
}

pub(crate) fn admin_setup() -> (AuthExt, String) {
    let e = entropy();
    let mut accounts = Accounts::new();
    let id = accounts
        .bootstrap_admin("Root", |_| false, &e, 0)
        .expect("admin");
    let mut ext = ext(accounts);
    ext.mark_fresh(&id, 0);
    (ext, id)
}

#[test]
fn unrelated_paths_are_not_handled() {
    let (mut ext, _) = admin_setup();
    assert!(
        ext.handle(&request("GET", "/api/nodes", ""), None, "ip", 0)
            .is_none()
    );
}

#[test]
fn bootstrap_is_lan_only_and_time_limited() {
    let mut ext = ext(Accounts::new());
    let body = r#"{"name":"Root"}"#;
    let public = call(
        &mut ext,
        &request("POST", "/api/webauthn/bootstrap/begin", body),
        None,
        "8.8.8.8",
        1,
    );
    assert_eq!(public.status, 401);
    let late = call(
        &mut ext,
        &request("POST", "/api/webauthn/bootstrap/begin", body),
        None,
        "192.168.1.5",
        11 * 60 * 1000,
    );
    assert_eq!(late.status, 401);
    let ok = call(
        &mut ext,
        &request("POST", "/api/webauthn/bootstrap/begin", body),
        None,
        "192.168.1.5",
        1000,
    );
    assert_eq!(ok.status, 200);
    assert!(ok.body.contains("challenge"));
    let status = call(
        &mut ext,
        &request("GET", "/api/webauthn/status", ""),
        None,
        "192.168.1.5",
        2000,
    );
    assert!(status.body.contains(r#""bootstrap":true"#));
    let closed = call(
        &mut ext,
        &request("GET", "/api/webauthn/status", ""),
        None,
        "8.8.8.8",
        2000,
    );
    assert!(closed.body.contains(r#""bootstrap":false"#));
}

#[test]
fn users_api_needs_an_admin_session() {
    let (mut ext, admin) = admin_setup();
    let anon = call(&mut ext, &request("GET", "/api/users", ""), None, "ip", 1);
    assert_eq!(anon.status, 401);
    let created = call(
        &mut ext,
        &request("POST", "/api/users", r#"{"name":"Maria","role":"user"}"#),
        Some(&admin),
        "ip",
        2,
    );
    assert_eq!(created.status, 200, "{}", created.body);
    let value: serde_json::Value = serde_json::from_str(&created.body).expect("json");
    let user = value["id"].as_str().expect("id").to_owned();
    let token = value["invite"].as_str().expect("invite").to_owned();
    assert_eq!(token.len(), 48);
    let forbidden = call(
        &mut ext,
        &request("GET", "/api/users", ""),
        Some(&user),
        "ip",
        3,
    );
    assert_eq!(forbidden.status, 403);
    let me = call(
        &mut ext,
        &request("GET", "/api/users/me", ""),
        Some(&user),
        "ip",
        3,
    );
    assert!(me.body.contains("Maria"));
    let mut check = request("POST", "/api/webauthn/invite/check", "");
    check.invite = Some(token);
    let checked = call(&mut ext, &check, None, "ip", 4);
    assert_eq!(checked.status, 200);
    assert!(checked.body.contains("Maria"));
    let mut bad = request("POST", "/api/webauthn/invite/check", "");
    bad.invite = Some("x".repeat(48));
    assert_eq!(call(&mut ext, &bad, None, "ip", 5).status, 401);
}

#[test]
fn deleting_a_user_revokes_sessions_and_protects_the_last_admin() {
    let (mut ext, admin) = admin_setup();
    let created = call(
        &mut ext,
        &request("POST", "/api/users", r#"{"name":"Luca","role":"user"}"#),
        Some(&admin),
        "ip",
        1,
    );
    let value: serde_json::Value = serde_json::from_str(&created.body).expect("json");
    let user = value["id"].as_str().expect("id").to_owned();
    let body = format!(r#"{{"id":"{user}"}}"#);
    let deleted = call(
        &mut ext,
        &request("POST", "/api/users/delete", &body),
        Some(&admin),
        "ip",
        2,
    );
    assert_eq!(deleted.status, 200);
    assert_eq!(deleted.revoke.as_deref(), Some(user.as_str()));
    let own = format!(r#"{{"id":"{admin}"}}"#);
    let last = call(
        &mut ext,
        &request("POST", "/api/users/delete", &own),
        Some(&admin),
        "ip",
        3,
    );
    assert_eq!(last.status, 400);
    let _ = Role::Admin;
}

#[test]
fn apps_can_be_listed_by_users_but_controlled_only_by_admins() {
    let (mut ext, admin) = admin_setup();
    let created = call(
        &mut ext,
        &request("POST", "/api/users", r#"{"name":"Sara","role":"user"}"#),
        Some(&admin),
        "ip",
        1,
    );
    let value: serde_json::Value = serde_json::from_str(&created.body).expect("json");
    let user = value["id"].as_str().expect("id").to_owned();
    let listed = call(
        &mut ext,
        &request("GET", "/api/apps", ""),
        Some(&user),
        "ip",
        2,
    );
    assert!(listed.body.contains("solar.widgets"));
    let stop = r#"{"id":"solar.widgets"}"#;
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/apps/stop", stop),
            Some(&user),
            "ip",
            3
        )
        .status,
        403
    );
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/apps/stop", stop),
            Some(&admin),
            "ip",
            4
        )
        .status,
        200
    );
    assert!(!apps::lock(&ext.apps).is_running("solar.widgets"));
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/apps/start", stop),
            Some(&admin),
            "ip",
            5
        )
        .status,
        200
    );
    assert!(apps::lock(&ext.apps).is_running("solar.widgets"));
    let console = r#"{"id":"solar.console"}"#;
    assert_eq!(
        call(
            &mut ext,
            &request("POST", "/api/apps/stop", console),
            Some(&admin),
            "ip",
            6
        )
        .status,
        400
    );
}
