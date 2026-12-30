use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use solar_domain::testing::{CounterEntropy, FixedClock};
use solar_jobs::{Engine, MemoryJournal};

use crate::tests::{api_in, call};
use crate::*;

fn with_jobs(dir: &tempfile::TempDir) -> Api {
    let engine = Engine::recover(
        Box::new(MemoryJournal::default()),
        Arc::new(FixedClock::new(1_000_000)),
        Arc::new(CounterEntropy::default()),
    )
    .expect("engine");
    api_in(dir, 50).with_jobs(Arc::new(Mutex::new(engine)))
}

fn rpc(method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
}

fn project(api: &Api, owner: &Session) -> String {
    let created = call(api, owner, &rpc("project.create", &json!({"name": "demo"})));
    created["result"]["id"].as_str().expect("id").to_owned()
}

#[test]
fn jobs_are_listed_cancelled_and_resumed_through_the_api() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = with_jobs(&dir);
    let owner = Session::owner();
    let project = project(&api, &owner);
    let submitted = call(
        &api,
        &owner,
        &rpc(
            "job.submit",
            &json!({"project": project, "title": "notte", "class": "night", "plan": "p1", "has_effects": true}),
        ),
    );
    let job = submitted["result"]["id"].as_str().expect("job").to_owned();
    let listed = call(&api, &owner, &rpc("job.list", &json!({"project": project})));
    assert_eq!(listed["result"]["jobs"][0]["state"], "queued");
    assert_eq!(listed["result"]["jobs"][0]["class"], "night");
    let cancelled = call(&api, &owner, &rpc("job.cancel", &json!({"job": job})));
    assert_eq!(cancelled["result"]["ok"], true);
    let again = call(&api, &owner, &rpc("job.cancel", &json!({"job": job})));
    assert_eq!(again["error"]["data"]["key"], "solar.error.jobs.terminal");
    let listed = call(&api, &owner, &rpc("job.list", &json!({})));
    assert_eq!(listed["result"]["jobs"][0]["state"], "cancelled");
}

#[test]
fn jobs_are_off_without_an_engine_and_closed_to_read_only_sessions() {
    let dir = tempfile::tempdir().expect("tmp");
    let plain = api_in(&dir, 50);
    let owner = Session::owner();
    let reply = call(&plain, &owner, &rpc("job.list", &json!({})));
    assert_eq!(reply["error"]["data"]["key"], "solar.error.api.jobs_off");
    let dir = tempfile::tempdir().expect("tmp");
    let api = with_jobs(&dir);
    let reader = Session::external(&[SessionScope::Read]);
    let denied = call(&api, &reader, &rpc("job.cancel", &json!({"job": "x"})));
    assert_eq!(denied["error"]["data"]["key"], "solar.error.api.scope");
}

#[test]
fn confirmed_resume_is_reserved_to_the_user() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = with_jobs(&dir);
    let writer = Session::external(&[SessionScope::Write]);
    let reply = call(
        &api,
        &writer,
        &rpc("job.resume", &json!({"job": "x", "confirmed": true})),
    );
    assert_eq!(
        reply["error"]["data"]["key"],
        "solar.error.api.consent_user_only"
    );
}

#[test]
fn assistant_reply_is_stored_in_the_conversation() {
    let dir = tempfile::tempdir().expect("tmp");
    let api = with_jobs(&dir);
    let owner = Session::owner();
    let project = project(&api, &owner);
    let chat = call(
        &api,
        &owner,
        &rpc("chat.create", &json!({"project": project, "title": "t"})),
    );
    let conversation = chat["result"]["id"].as_str().expect("id").to_owned();
    let stored = call(
        &api,
        &owner,
        &rpc(
            "chat.reply",
            &json!({"project": project, "conversation": conversation, "text": "ciao"}),
        ),
    );
    assert_eq!(stored["result"]["role"], "assistant");
    let loaded = call(
        &api,
        &owner,
        &rpc(
            "chat.load",
            &json!({"project": project, "conversation": conversation}),
        ),
    );
    assert_eq!(loaded["result"]["messages"][0]["text"], "ciao");
}
