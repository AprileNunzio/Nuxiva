use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use solar_domain::testing::{CounterEntropy, FixedClock};
use solar_guard::{AuditChain, MemorySink};
use solar_projects::ProjectStore;
use solar_vault::{StaticKeySource, Vault};

use crate::*;

struct Duplex {
    input: Cursor<Vec<u8>>,
    output: Vec<u8>,
}
impl std::io::Read for Duplex {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.input.read(buf)
    }
}
impl std::io::Write for Duplex {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.output.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub(crate) fn api_in(dir: &tempfile::TempDir, timeout_ms: u64) -> Api {
    let clock = Arc::new(FixedClock::new(1_000_000));
    let entropy = Arc::new(CounterEntropy::default());
    let store = ProjectStore::open(dir.path(), clock.clone(), entropy.clone()).expect("store");
    let vault = Arc::new(
        Vault::from_source(&StaticKeySource::new([5; 32]), entropy.clone()).expect("vault"),
    );
    Api::new(
        store,
        vault,
        clock,
        entropy,
        Box::new(MemorySink::default()),
        AuditChain::default(),
        ApiConfig {
            consent_timeout: Duration::from_millis(timeout_ms),
        },
    )
}

pub(crate) fn call(api: &Api, session: &Session, value: &Value) -> Value {
    let bytes = serde_json::to_vec(value).expect("enc");
    serde_json::from_slice(&api.handle(session, &bytes).expect("reply")).expect("dec")
}

fn subset(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => e
            .iter()
            .all(|(k, v)| a.get(k).is_some_and(|x| subset(v, x))),
        (Value::Array(e), Value::Array(a)) => {
            e.len() == a.len() && e.iter().zip(a).all(|(x, y)| subset(x, y))
        }
        _ => expected == actual,
    }
}

#[test]
fn golden_fixtures() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_in(&dir, 50);
    let owner = Session::owner();
    let text = include_str!("../../../fixtures/api/basic.json");
    let steps: Vec<Value> = serde_json::from_str(text).expect("fixture");
    let mut saved: Vec<(String, String)> = Vec::new();
    for step in steps {
        let mut raw = step["request"].to_string();
        for (name, value) in &saved {
            raw = raw.replace(&format!("${name}"), value);
        }
        let reply = call(&api, &owner, &serde_json::from_str(&raw).expect("req"));
        if let Some(key) = step.get("error").and_then(Value::as_str) {
            assert_eq!(reply["error"]["data"]["key"], key, "{raw}");
        } else {
            assert!(
                subset(&step["result"], &reply["result"]),
                "{raw} -> {reply}"
            );
        }
        if let Some(map) = step.get("save").and_then(Value::as_object) {
            for (name, pointer) in map {
                let value = reply
                    .pointer(pointer.as_str().expect("ptr"))
                    .and_then(Value::as_str)
                    .expect("saved");
                saved.push((name.clone(), value.to_owned()));
            }
        }
    }
}

#[test]
fn protocol_abuse_is_contained() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_in(&dir, 50);
    let owner = Session::owner();
    let parse = |bytes: &[u8]| -> Value {
        serde_json::from_slice(&api.handle(&owner, bytes).expect("r")).expect("d")
    };
    assert_eq!(parse(b"{").pointer("/error/code"), Some(&json!(-32700)));
    assert_eq!(
        parse(br#"{"jsonrpc":"1.0","id":1,"method":"system.info"}"#).pointer("/error/code"),
        Some(&json!(-32600))
    );
    assert_eq!(
        parse(br#"{"jsonrpc":"2.0","id":{"a":1},"method":"system.info"}"#).pointer("/error/code"),
        Some(&json!(-32600))
    );
    assert_eq!(
        parse(br#"{"jsonrpc":"2.0","id":1,"method":"system.info","x":1}"#).pointer("/error/code"),
        Some(&json!(-32700))
    );
    let deep = format!("{}1{}", "[".repeat(40), "]".repeat(40));
    assert_eq!(
        parse(deep.as_bytes()).pointer("/error/code"),
        Some(&json!(-32600))
    );
    let huge = vec![b' '; MAX_FRAME + 1];
    assert_eq!(parse(&huge).pointer("/error/code"), Some(&json!(-32600)));
    assert!(
        api.handle(&owner, br#"{"jsonrpc":"2.0","method":"system.info"}"#)
            .is_none()
    );
}

#[test]
fn scopes_and_tokens() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_in(&dir, 50);
    let reader = Session::external(&[
        SessionScope::Read,
        SessionScope::Admin,
        SessionScope::Consent,
    ]);
    let create = json!({"jsonrpc":"2.0","id":1,"method":"project.create","params":{"name":"x"}});
    assert_eq!(
        call(&api, &reader, &create)["error"]["data"]["key"],
        "solar.error.api.scope"
    );
    assert_eq!(
        call(
            &api,
            &reader,
            &json!({"jsonrpc":"2.0","id":1,"method":"project.set_mode","params":{"id":"0".repeat(32),"mode":"direct"}})
        )["error"]["data"]["key"],
        "solar.error.api.scope"
    );
    let token = api.issue_token(Session::owner()).expect("token");
    assert_eq!(token.len(), 64);
    let ok = api
        .handle_with_token(&token, create.to_string().as_bytes())
        .expect("r");
    assert!(
        serde_json::from_slice::<Value>(&ok)
            .expect("d")
            .get("result")
            .is_some()
    );
    let bad = api
        .handle_with_token("nope", create.to_string().as_bytes())
        .expect("r");
    assert!(
        String::from_utf8(bad)
            .expect("s")
            .contains("unauthenticated")
    );
    assert!(api.revoke_token(&token));
    let gone = api
        .handle_with_token(&token, create.to_string().as_bytes())
        .expect("r");
    assert!(
        String::from_utf8(gone)
            .expect("s")
            .contains("unauthenticated")
    );
}

#[test]
fn external_cannot_approve_its_own_consent_nor_enable_direct() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = Arc::new(api_in(&dir, 3000));
    let owner = Session::owner();
    let created = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":1,"method":"project.create","params":{"name":"p"}}),
    );
    let project = created["result"]["id"].as_str().expect("id").to_owned();
    let external = Session::external(&[SessionScope::Read, SessionScope::Write]);
    let worker = {
        let api = Arc::clone(&api);
        let external = external.clone();
        let project = project.clone();
        std::thread::spawn(move || {
            call(
                &api,
                &external,
                &json!({"jsonrpc":"2.0","id":2,"method":"fs.write","params":{"project":project,"path":"a.txt","text":"x"}}),
            )
        })
    };
    let mut pending = Vec::new();
    for _ in 0..200 {
        let reply = call(
            &api,
            &owner,
            &json!({"jsonrpc":"2.0","id":3,"method":"consent.pending"}),
        );
        pending = reply["result"]["pending"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !pending.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["risk"], "personal");
    let id = pending[0]["id"].clone();
    let forged = Session {
        scopes: Session::owner().scopes,
        actor: crate::Actor::External,
    };
    let denied = call(
        &api,
        &forged,
        &json!({"jsonrpc":"2.0","id":4,"method":"consent.answer","params":{"id":id,"answer":"project"}}),
    );
    assert_eq!(
        denied["error"]["data"]["key"],
        "solar.error.api.consent_user_only"
    );
    let direct = call(
        &api,
        &forged,
        &json!({"jsonrpc":"2.0","id":5,"method":"project.set_mode","params":{"id":project,"mode":"direct"}}),
    );
    assert_eq!(
        direct["error"]["data"]["key"],
        "solar.error.api.direct_user_only"
    );
    let granted = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":6,"method":"consent.answer","params":{"id":id,"answer":"once"}}),
    );
    assert_eq!(granted["result"]["ok"], true);
    assert_eq!(worker.join().expect("join")["result"]["ok"], true);
}

#[test]
fn unanswered_consent_times_out_as_denied() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_in(&dir, 30);
    let owner = Session::owner();
    let created = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":1,"method":"project.create","params":{"name":"p"}}),
    );
    let project = created["result"]["id"].as_str().expect("id").to_owned();
    let external = Session::external(&[SessionScope::Read]);
    let reply = call(
        &api,
        &external,
        &json!({"jsonrpc":"2.0","id":2,"method":"fs.read","params":{"project":project,"path":"a.txt"}}),
    );
    assert_eq!(reply["error"]["data"]["key"], "solar.error.guard.denied");
}

#[test]
fn direct_mode_is_user_only_and_bounded() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_in(&dir, 30);
    let owner = Session::owner();
    let created = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":1,"method":"project.create","params":{"name":"p"}}),
    );
    let project = created["result"]["id"].as_str().expect("id").to_owned();
    let too_long = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":2,"method":"project.set_mode","params":{"id":project,"mode":"direct","minutes":9999}}),
    );
    assert_eq!(
        too_long["error"]["data"]["key"],
        "solar.error.api.direct_minutes"
    );
    let ok = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":3,"method":"project.set_mode","params":{"id":project,"mode":"direct","minutes":5}}),
    );
    assert_eq!(ok["result"]["mode"], "direct");
    let back = call(
        &api,
        &owner,
        &json!({"jsonrpc":"2.0","id":4,"method":"project.set_mode","params":{"id":project,"mode":"sandbox"}}),
    );
    assert_eq!(back["result"]["mode"], "sandbox");
}

#[test]
fn framed_stream_session() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = api_in(&dir, 30);
    let token = api.issue_token(Session::owner()).expect("token");
    let mut input = Vec::new();
    write_frame(&mut input, token.as_bytes()).expect("w");
    write_frame(
        &mut input,
        br#"{"jsonrpc":"2.0","id":1,"method":"system.info"}"#,
    )
    .expect("w");
    let mut duplex = Duplex {
        input: Cursor::new(input),
        output: Vec::new(),
    };
    serve_stream(&api, &mut duplex).expect("serve");
    let mut out = Cursor::new(duplex.output);
    assert_eq!(read_frame(&mut out).expect("f").expect("ok"), b"ok");
    let reply: Value =
        serde_json::from_slice(&read_frame(&mut out).expect("f").expect("r")).expect("d");
    assert_eq!(reply["result"]["api_version"], "1.0");
    let mut bad = Cursor::new(vec![0, 0, 0, 9, 1]);
    assert!(read_frame(&mut bad).is_err());
    let mut huge = Cursor::new(vec![0xff, 0xff, 0xff, 0xff]);
    assert!(read_frame(&mut huge).is_err());
    assert!(
        read_frame(&mut Cursor::new(Vec::<u8>::new()))
            .expect("eof")
            .is_none()
    );
}

#[cfg(unix)]
#[test]
fn unix_socket_roundtrip() {
    use std::io::{Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    let dir = tempfile::tempdir().expect("tmp");
    let api = Arc::new(api_in(&dir, 30));
    let token = api.issue_token(Session::owner()).expect("token");
    let path = dir.path().join("solar.sock");
    let listener = UnixListener::bind(&path).expect("bind");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("perm");
    let server = Arc::clone(&api);
    std::thread::spawn(move || serve_unix(&server, &listener));
    let mut stream = UnixStream::connect(&path).expect("connect");
    write_frame(&mut stream, token.as_bytes()).expect("w");
    assert_eq!(read_frame(&mut stream).expect("f").expect("ok"), b"ok");
    write_frame(
        &mut stream,
        br#"{"jsonrpc":"2.0","id":1,"method":"project.list"}"#,
    )
    .expect("w");
    let reply: Value =
        serde_json::from_slice(&read_frame(&mut stream).expect("f").expect("r")).expect("d");
    assert!(reply["result"]["projects"].is_array());
    let mut wrong = UnixStream::connect(&path).expect("connect");
    write_frame(&mut wrong, b"bad-token").expect("w");
    assert_eq!(read_frame(&mut wrong).expect("f").expect("no"), b"no");
    let mut rest = Vec::new();
    wrong.write_all(b"").expect("w");
    let _ = wrong.read_to_end(&mut rest);
}
