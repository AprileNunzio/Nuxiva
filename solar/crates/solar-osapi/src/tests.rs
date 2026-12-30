use solar_console::{ApiExtension, Request};
use solar_settings::{Kind, Risk, Scope, SettingDef, Settings, Value};

use crate::{Chain, Directory, Identity, MemoryProfiles, OsApi};

#[derive(Debug)]
struct Dir;

impl Directory for Dir {
    fn identity(&self, user: &str) -> Option<Identity> {
        match user {
            "anna" => Some(Identity {
                id: "anna".into(),
                name: "Anna".into(),
                admin: false,
                groups: vec!["famiglia".into()],
                capabilities: vec!["apps.control".into()],
            }),
            "root" => Some(Identity {
                id: "root".into(),
                name: "Root".into(),
                admin: true,
                groups: vec![],
                capabilities: vec![],
            }),
            _ => None,
        }
    }
}

fn api() -> OsApi {
    let mut settings = Settings::new();
    settings
        .register(SettingDef {
            id: "ui.theme".into(),
            kind: Kind::Choice {
                options: vec!["light".into(), "dark".into()],
            },
            default: Value::Text("light".into()),
            scope: Scope::User,
            risk: Risk::Low,
            capability: None,
        })
        .expect("theme");
    settings
        .register(SettingDef {
            id: "net.port".into(),
            kind: Kind::Int {
                min: 1024,
                max: 65535,
            },
            default: Value::Int(8080),
            scope: Scope::Machine,
            risk: Risk::High,
            capability: Some("net.manage".into()),
        })
        .expect("port");
    OsApi::new(Box::new(Dir), Box::new(MemoryProfiles::default()), settings)
}

fn req(method: &str, path: &str, body: &str) -> Request {
    Request {
        method: method.into(),
        path: path.into(),
        origin: None,
        csrf: None,
        session: None,
        invite: None,
        body: body.as_bytes().to_vec(),
    }
}

fn call(api: &mut OsApi, user: Option<&str>, r: &Request) -> (u16, String) {
    let reply = api.handle(r, user, "peer", 1).expect("reply");
    (reply.status, reply.body)
}

#[test]
fn ignores_other_paths_and_requires_session() {
    let mut a = api();
    assert!(
        a.handle(&req("GET", "/api/nodes", ""), Some("anna"), "p", 1)
            .is_none()
    );
    assert_eq!(
        call(&mut a, None, &req("GET", "/api/v1/session", "")).0,
        401
    );
    assert_eq!(
        call(&mut a, Some("ghost"), &req("GET", "/api/v1/session", "")).0,
        401
    );
    assert_eq!(
        call(&mut a, Some("anna"), &req("GET", "/api/v1/nope", "")).0,
        404
    );
}

#[test]
fn session_contract_matches_the_client() {
    let mut a = api();
    let (status, body) = call(&mut a, Some("anna"), &req("GET", "/api/v1/session", ""));
    assert_eq!(status, 200);
    let v: serde_json::Value = serde_json::from_str(&body).expect("json");
    assert_eq!(v["user"], "anna");
    assert_eq!(v["role"], "user");
    assert_eq!(v["capabilities"][0], "apps.control");
    let (_, admin) = call(&mut a, Some("root"), &req("GET", "/api/v1/session", ""));
    assert!(admin.contains(r#""capabilities":["*"]"#));
}

#[test]
fn profile_round_trips_per_user() {
    let mut a = api();
    let (_, initial) = call(&mut a, Some("anna"), &req("GET", "/api/v1/profile", ""));
    let mut profile: serde_json::Value = serde_json::from_str(&initial).expect("json");
    profile["theme"] = "dark".into();
    let put = req("POST", "/api/v1/profile", &profile.to_string());
    assert_eq!(call(&mut a, Some("anna"), &put).0, 200);
    let (_, back) = call(&mut a, Some("anna"), &req("GET", "/api/v1/profile", ""));
    assert!(back.contains(r#""theme":"dark""#));
    let (_, other) = call(&mut a, Some("root"), &req("GET", "/api/v1/profile", ""));
    assert!(other.contains(r#""theme":"light""#));
    assert_eq!(
        call(&mut a, Some("anna"), &req("POST", "/api/v1/profile", "{")).0,
        400
    );
}

#[test]
fn settings_respect_scope_and_capability() {
    let mut a = api();
    let set = req(
        "POST",
        "/api/v1/settings/set",
        r#"{"id":"ui.theme","value":{"type":"text","value":"dark"}}"#,
    );
    assert_eq!(call(&mut a, Some("anna"), &set).0, 200);
    let get = req("POST", "/api/v1/settings/get", r#"{"id":"ui.theme"}"#);
    assert!(call(&mut a, Some("anna"), &get).1.contains("dark"));
    assert!(call(&mut a, Some("root"), &get).1.contains("light"));
    let port = req(
        "POST",
        "/api/v1/settings/set",
        r#"{"id":"net.port","value":{"type":"int","value":9000}}"#,
    );
    assert_eq!(call(&mut a, Some("anna"), &port).0, 403);
    assert_eq!(call(&mut a, Some("root"), &port).0, 200);
    let bad = req(
        "POST",
        "/api/v1/settings/set",
        r#"{"id":"net.port","value":{"type":"int","value":1}}"#,
    );
    assert_eq!(call(&mut a, Some("root"), &bad).0, 400);
    let unknown = req("POST", "/api/v1/settings/get", r#"{"id":"x.y"}"#);
    assert_eq!(call(&mut a, Some("anna"), &unknown).0, 404);
}

#[test]
fn vfs_check_applies_permissions() {
    let mut a = api();
    let own = req(
        "POST",
        "/api/v1/vfs/check",
        r#"{"path":"/utenti/anna/x","access":"write"}"#,
    );
    assert_eq!(call(&mut a, Some("anna"), &own).0, 200);
    let other = req(
        "POST",
        "/api/v1/vfs/check",
        r#"{"path":"/utenti/marco/x","access":"read"}"#,
    );
    assert_eq!(call(&mut a, Some("anna"), &other).0, 403);
    let admin = call(&mut a, Some("root"), &other);
    assert_eq!(admin.0, 403);
    let traversal = req(
        "POST",
        "/api/v1/vfs/check",
        r#"{"path":"/utenti/../sistema","access":"read"}"#,
    );
    assert_eq!(call(&mut a, Some("anna"), &traversal).0, 400);
}

#[test]
fn chain_returns_first_answer() {
    let mut chain = Chain::new(vec![Box::new(api())]);
    assert!(
        chain
            .handle(&req("GET", "/api/v1/session", ""), Some("anna"), "p", 1)
            .is_some()
    );
    assert!(
        chain
            .handle(&req("GET", "/other", ""), Some("anna"), "p", 1)
            .is_none()
    );
}
