#![allow(clippy::needless_pass_by_value)]
#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used
)]

use serde_json::{Value, json};

use crate::{MeetingError, apply, next_turns};

fn open() -> String {
    let event = json!({
        "op": "open", "id": "m1", "topic": "telaio", "chair": "ceo",
        "participants": [{"id": "meccanica", "role": "mech"}, {"id": "elettrica", "role": "elec"}],
        "rounds_max": 3, "budget_tokens": 1000
    });
    apply("", &event.to_string()).unwrap()
}

fn step(state: &str, event: Value) -> Result<String, MeetingError> {
    apply(state, &event.to_string())
}

fn post(from: &str, kind: &str, extra: Value) -> Value {
    let mut base = json!({"op": "post", "from": from, "kind": kind, "text": "testo"});
    if let (Some(b), Some(e)) = (base.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            b.insert(k.clone(), v.clone());
        }
    }
    base
}

fn parse(state: &str) -> Value {
    serde_json::from_str(state).unwrap()
}

#[test]
fn open_adds_chair_and_rejects_bad_input() {
    let state = parse(&open());
    assert_eq!(state["participants"].as_array().unwrap().len(), 3);
    assert_eq!(state["status"], "open");
    let bad = json!({"op": "open", "id": "a b", "topic": "x", "chair": "ceo", "participants": [{"id": "p", "role": ""}], "rounds_max": 1, "budget_tokens": 1});
    assert_eq!(
        apply("", &bad.to_string()).unwrap_err(),
        MeetingError::BadField("id")
    );
    assert_eq!(
        apply(&open(), &bad.to_string()).unwrap_err(),
        MeetingError::BadOp
    );
}

#[test]
fn objection_creates_obligation_that_blocks_close() {
    let mut state = step(&open(), post("meccanica", "position", json!({}))).unwrap();
    state = step(
        &state,
        post("elettrica", "objection", json!({"reply_to": 1})),
    )
    .unwrap();
    let turns: Value = serde_json::from_str(&next_turns(&state).unwrap()).unwrap();
    assert_eq!(turns[0]["speaker"], "meccanica");
    assert_eq!(turns[0]["reason"], "owes_answer");
    let blocked = step(
        &state,
        json!({"op": "close", "from": "ceo", "text": "fine"}),
    );
    assert_eq!(blocked.unwrap_err(), MeetingError::OpenObligations);
    state = step(&state, post("meccanica", "answer", json!({"reply_to": 2}))).unwrap();
    state = step(
        &state,
        json!({"op": "close", "from": "ceo", "text": "fine"}),
    )
    .unwrap();
    let parsed = parse(&state);
    assert_eq!(parsed["status"], "closed");
    assert_eq!(parsed["overridden"].as_array().unwrap().len(), 0);
}

#[test]
fn forced_close_records_overridden_objection() {
    let mut state = step(&open(), post("meccanica", "position", json!({}))).unwrap();
    state = step(
        &state,
        post("elettrica", "objection", json!({"reply_to": 1})),
    )
    .unwrap();
    state = step(
        &state,
        json!({"op": "close", "from": "ceo", "text": "chiuso", "force": true}),
    )
    .unwrap();
    assert_eq!(parse(&state)["overridden"], json!([2]));
}

#[test]
fn only_chair_decides_and_advances() {
    let state = open();
    assert_eq!(
        step(&state, post("meccanica", "decision", json!({}))).unwrap_err(),
        MeetingError::NotChair
    );
    assert_eq!(
        step(&state, json!({"op": "advance", "from": "meccanica"})).unwrap_err(),
        MeetingError::NotChair
    );
    assert_eq!(
        step(
            &state,
            json!({"op": "close", "from": "meccanica", "text": "x"})
        )
        .unwrap_err(),
        MeetingError::NotChair
    );
    assert!(step(&state, post("ceo", "decision", json!({}))).is_ok());
}

#[test]
fn answer_rules_are_enforced() {
    let mut state = step(&open(), post("meccanica", "position", json!({}))).unwrap();
    state = step(
        &state,
        post("elettrica", "objection", json!({"reply_to": 1})),
    )
    .unwrap();
    assert!(step(&state, post("elettrica", "answer", json!({"reply_to": 2}))).is_err());
    assert!(step(&state, post("meccanica", "answer", json!({"reply_to": 1}))).is_err());
    state = step(&state, post("meccanica", "answer", json!({"reply_to": 2}))).unwrap();
    assert!(step(&state, post("meccanica", "answer", json!({"reply_to": 2}))).is_err());
}

#[test]
fn self_objection_and_unknown_targets_fail() {
    let state = step(&open(), post("meccanica", "position", json!({}))).unwrap();
    assert!(
        step(
            &state,
            post("meccanica", "objection", json!({"reply_to": 1}))
        )
        .is_err()
    );
    assert_eq!(
        step(
            &state,
            post("elettrica", "objection", json!({"reply_to": 99}))
        )
        .unwrap_err(),
        MeetingError::NoSuchMessage
    );
    assert!(step(&state, post("intruso", "position", json!({}))).is_err());
    assert!(
        step(
            &state,
            post("elettrica", "question", json!({"to": "elettrica"}))
        )
        .is_err()
    );
}

#[test]
fn evidence_requires_valid_verdict() {
    let state = open();
    let good = json!({"evidence": {"tool": "mech_check", "key": "beam1", "verdict": "pass"}});
    let bad = json!({"evidence": {"tool": "mech_check", "key": "beam1", "verdict": "ok"}});
    assert!(step(&state, post("meccanica", "evidence", good)).is_ok());
    assert!(step(&state, post("meccanica", "evidence", bad)).is_err());
    assert!(step(&state, post("meccanica", "evidence", json!({}))).is_err());
}

#[test]
fn budget_and_rounds_exhaust_the_meeting() {
    let state = step(
        &open(),
        post("meccanica", "position", json!({"tokens": 5000})),
    )
    .unwrap();
    assert_eq!(parse(&state)["status"], "exhausted");
    assert_eq!(
        step(&state, post("meccanica", "position", json!({}))).unwrap_err(),
        MeetingError::NotOpen
    );
    let mut rounds = open();
    for _ in 0..3 {
        rounds = step(&rounds, json!({"op": "advance", "from": "ceo"})).unwrap();
    }
    assert_eq!(parse(&rounds)["status"], "exhausted");
    assert!(next_turns(&rounds).unwrap().contains("[]"));
}

#[test]
fn round_turns_then_chair() {
    let mut state = open();
    let turns: Value = serde_json::from_str(&next_turns(&state).unwrap()).unwrap();
    assert_eq!(turns.as_array().unwrap().len(), 2);
    state = step(&state, post("meccanica", "position", json!({}))).unwrap();
    state = step(&state, post("elettrica", "position", json!({}))).unwrap();
    let turns: Value = serde_json::from_str(&next_turns(&state).unwrap()).unwrap();
    assert_eq!(turns[0]["speaker"], "ceo");
}

#[test]
fn hostile_text_is_sanitized_and_inputs_bounded() {
    let hostile = json!({"text": "<script>alert(1)</script>\u{0}\\ `x`"});
    let state = step(&open(), post("meccanica", "position", hostile)).unwrap();
    let text = parse(&state)["messages"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        !text.contains('<')
            && !text.contains('`')
            && !text.contains('\\')
            && !text.contains('\u{0}')
    );
    let huge = "x".repeat(crate::MAX_INPUT + 1);
    assert_eq!(apply(&huge, "{}").unwrap_err(), MeetingError::TooLarge);
    assert_eq!(
        apply("{broken", &post("ceo", "position", json!({})).to_string()).unwrap_err(),
        MeetingError::BadJson
    );
    assert_eq!(apply(&open(), "not json").unwrap_err(), MeetingError::BadOp);
}
