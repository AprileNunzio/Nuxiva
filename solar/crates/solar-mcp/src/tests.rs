use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use solar_api::{Api, ApiConfig, Session, SessionScope};
use solar_domain::testing::{CounterEntropy, FixedClock};
use solar_guard::{AuditChain, MemorySink};
use solar_projects::ProjectStore;
use solar_vault::{StaticKeySource, Vault};

use crate::*;

fn server(dir: &tempfile::TempDir, scopes: &[SessionScope]) -> McpServer {
    let clock = Arc::new(FixedClock::new(1));
    let entropy = Arc::new(CounterEntropy::default());
    let store = ProjectStore::open(dir.path(), clock.clone(), entropy.clone()).expect("store");
    let vault =
        Arc::new(Vault::from_source(&StaticKeySource::new([6; 32]), entropy.clone()).expect("v"));
    let api = Api::new(
        store,
        vault,
        clock,
        entropy,
        Box::new(MemorySink::default()),
        AuditChain::default(),
        ApiConfig {
            consent_timeout: Duration::from_millis(30),
        },
    );
    McpServer::new(Arc::new(api), Session::external(scopes))
}

fn ask(s: &McpServer, value: &Value) -> Value {
    serde_json::from_str(&s.handle_line(&value.to_string()).expect("reply")).expect("json")
}

#[test]
fn handshake_and_listing() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = server(&dir, &[SessionScope::Read, SessionScope::Write]);
    let init = ask(
        &s,
        &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
    );
    assert_eq!(init["result"]["protocolVersion"], PROTOCOL_VERSION);
    assert!(
        s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .is_none()
    );
    let list = ask(&s, &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
    assert_eq!(
        list["result"]["tools"].as_array().expect("arr").len(),
        TOOLS.len()
    );
    assert_eq!(
        ask(&s, &json!({"jsonrpc":"2.0","id":3,"method":"ping"}))["result"],
        json!({})
    );
}

#[test]
fn tool_calls_and_isolation_from_dangerous_defaults() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = server(&dir, &[SessionScope::Read, SessionScope::Write]);
    let created = ask(
        &s,
        &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solar_project_create","arguments":{"name":"P"}}}),
    );
    assert_eq!(created["result"]["isError"], false);
    let text = created["result"]["content"][0]["text"]
        .as_str()
        .expect("text");
    let project = serde_json::from_str::<Value>(text).expect("j")["id"]
        .as_str()
        .expect("id")
        .to_owned();
    let write = ask(
        &s,
        &json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"solar_fs_write","arguments":{"project":project,"path":"a.txt","text":"x"}}}),
    );
    assert_eq!(write["result"]["isError"], true);
    assert_eq!(
        write["result"]["content"][0]["text"],
        "solar.error.guard.denied"
    );
    let listed = ask(
        &s,
        &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"solar_project_list","arguments":{}}}),
    );
    assert_eq!(listed["result"]["isError"], false);
}

#[test]
fn read_only_session_cannot_write() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = server(&dir, &[SessionScope::Read]);
    let out = ask(
        &s,
        &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solar_project_create","arguments":{"name":"P"}}}),
    );
    assert_eq!(out["result"]["content"][0]["text"], "solar.error.api.scope");
}

#[test]
fn malformed_input_is_rejected() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = server(&dir, &[SessionScope::Read]);
    assert_eq!(
        ask(
            &s,
            &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"rm_rf"}})
        )["error"]["code"],
        -32602
    );
    assert_eq!(
        ask(
            &s,
            &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solar_fs_list","arguments":[]}})
        )["error"]["code"],
        -32602
    );
    assert_eq!(
        ask(&s, &json!({"jsonrpc":"2.0","id":1,"method":"x"}))["error"]["code"],
        -32601
    );
    assert_eq!(
        ask(&s, &json!({"jsonrpc":"2.0","id":{"a":1},"method":"ping"}))["error"]["code"],
        -32600
    );
    let bad: Value = serde_json::from_str(&s.handle_line("{").expect("r")).expect("j");
    assert_eq!(bad["error"]["code"], -32700);
    let extra = ask(
        &s,
        &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solar_project_list","arguments":{"evil":1}}}),
    );
    assert_eq!(
        extra["result"]["content"][0]["text"],
        "solar.error.api.params"
    );
}

#[test]
fn stdio_loop_and_limits() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = server(&dir, &[SessionScope::Read]);
    let input = "\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n";
    let mut out = Vec::new();
    serve_lines(&s, &mut Cursor::new(input.as_bytes().to_vec()), &mut out).expect("serve");
    assert_eq!(String::from_utf8(out).expect("s").lines().count(), 2);
    let huge = vec![b'a'; MAX_LINE + 10];
    assert!(serve_lines(&s, &mut Cursor::new(huge), &mut Vec::new()).is_err());
}
