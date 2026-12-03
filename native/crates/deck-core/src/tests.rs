use crate::{Answer, Config, DeckError, Layout, Reason, Request, Verdict, decide, decide_json};

fn request(raw: &str) -> Request {
    serde_json::from_str(raw).expect("request")
}

fn run(raw: &str) -> crate::Outcome {
    decide(&request(raw), &Config::default()).expect("outcome")
}

#[test]
fn same_widget_is_replaced_in_place() {
    let out = run(
        r#"{"surfaces":[{"key":"weather","widget":"weather","category":"info","entities":["napoli"],"age_ms":1000,"idle_ms":1000,"fullscreen":true}],
        "incoming":{"arrivals":[{"widget":"weather","category":"info","entities":["roma"]}],"visual":true}}"#,
    );
    assert_eq!(out.decisions[0].verdict, Verdict::Replace);
    assert_eq!(out.decisions[0].reason, Reason::SameWidget);
    assert!(out.close.is_empty());
    assert_eq!(out.answer, Answer::Surface);
}

#[test]
fn same_place_and_category_sits_beside() {
    let out = run(
        r#"{"surfaces":[{"key":"weather","widget":"weather","category":"info","entities":["napoli"],"age_ms":5000,"idle_ms":60000,"fullscreen":true}],
        "incoming":{"arrivals":[{"widget":"air_quality","category":"info","entities":["napoli"]}],"visual":true}}"#,
    );
    assert_eq!(out.decisions[0].verdict, Verdict::Pair);
    assert_eq!(out.layout, Layout::Split);
    assert_eq!(out.release, vec!["weather".to_owned()]);
    assert!(out.close.is_empty());
}

#[test]
fn unrelated_idle_widget_is_closed_so_the_answer_shows() {
    let out = run(
        r#"{"surfaces":[{"key":"weather","widget":"weather","category":"info","entities":["napoli"],"age_ms":120000,"idle_ms":120000,"fullscreen":true}],
        "incoming":{"arrivals":[{"widget":"timer","category":"personal","entities":[]}],"visual":true}}"#,
    );
    assert_eq!(out.decisions[0].verdict, Verdict::Close);
    assert_eq!(out.close, vec!["weather".to_owned()]);
    assert_eq!(out.layout, Layout::Solo);
    assert_eq!(out.answer, Answer::Surface);
}

#[test]
fn answer_without_surface_never_hides_behind_fullscreen() {
    let out = run(
        r#"{"surfaces":[{"key":"weather","widget":"weather","category":"info","entities":["napoli"],"age_ms":5000,"idle_ms":60000,"fullscreen":true}],
        "incoming":{"entities":["napoli"],"category":"info","visual":false}}"#,
    );
    assert_eq!(out.decisions[0].verdict, Verdict::Pair);
    assert_eq!(out.answer, Answer::Overlay);
    assert_eq!(out.release, vec!["weather".to_owned()]);
}

#[test]
fn plain_answer_after_unrelated_widget_closes_it() {
    let out = run(
        r#"{"surfaces":[{"key":"weather","widget":"weather","category":"info","entities":["napoli"],"age_ms":90000,"idle_ms":90000,"fullscreen":true}],
        "incoming":{"visual":false}}"#,
    );
    assert_eq!(out.close, vec!["weather".to_owned()]);
    assert_eq!(out.answer, Answer::Caption);
}

#[test]
fn engaged_widget_is_parked_not_closed() {
    let out = run(
        r#"{"surfaces":[{"key":"weather","widget":"weather","category":"info","entities":["napoli"],"age_ms":30000,"idle_ms":3000,"fullscreen":true}],
        "incoming":{"arrivals":[{"widget":"timer","category":"personal"}],"visual":true}}"#,
    );
    assert_eq!(out.decisions[0].verdict, Verdict::Park);
    assert_eq!(out.decisions[0].reason, Reason::Engaged);
    assert_eq!(out.release, vec!["weather".to_owned()]);
}

#[test]
fn pinned_and_essential_survive() {
    let out = run(
        r#"{"surfaces":[{"key":"a","widget":"a","pinned":true,"age_ms":999999,"idle_ms":999999},{"key":"b","widget":"b","essential":true,"age_ms":999999,"idle_ms":999999}],
        "incoming":{"visual":true,"arrivals":[{"widget":"c"}]}}"#,
    );
    assert!(out.close.is_empty());
    assert_eq!(out.keep.len(), 2);
    assert_eq!(out.layout, Layout::Split);
}

#[test]
fn media_in_full_screen_is_kept_and_answer_overlays() {
    let out = run(
        r#"{"surfaces":[{"key":"tv","widget":"tv","fullscreen":true,"holds":true,"age_ms":1,"idle_ms":999999}],
        "incoming":{"visual":false}}"#,
    );
    assert_eq!(out.decisions[0].verdict, Verdict::Keep);
    assert!(out.release.is_empty());
    assert_eq!(out.answer, Answer::Overlay);
}

#[test]
fn stale_context_loses_affinity() {
    let fresh = run(
        r#"{"surfaces":[{"key":"w","widget":"w","category":"info","entities":["napoli"],"age_ms":1000,"idle_ms":99999}],
        "incoming":{"entities":["napoli"],"category":"info"}}"#,
    );
    let stale = run(
        r#"{"surfaces":[{"key":"w","widget":"w","category":"info","entities":["napoli"],"age_ms":900000,"idle_ms":99999}],
        "incoming":{"entities":["napoli"],"category":"info"}}"#,
    );
    assert!(fresh.decisions[0].affinity_bps > stale.decisions[0].affinity_bps);
    assert_eq!(fresh.decisions[0].verdict, Verdict::Pair);
    assert_eq!(stale.decisions[0].verdict, Verdict::Close);
}

#[test]
fn split_is_capped_and_weakest_unprotected_close() {
    let out = run(r#"{"surfaces":[
        {"key":"a","widget":"a","category":"info","entities":["x"],"age_ms":1,"idle_ms":99999},
        {"key":"b","widget":"b","category":"info","entities":["x","y"],"age_ms":1,"idle_ms":99999},
        {"key":"c","widget":"c","category":"info","entities":["x","z"],"age_ms":1,"idle_ms":99999}],
        "incoming":{"arrivals":[{"widget":"n","category":"info","entities":["x"]}],"visual":true}}"#);
    assert_eq!(out.keep.len(), 2);
    assert_eq!(out.close.len(), 1);
}

#[test]
fn rejects_bad_input() {
    assert_eq!(
        decide_json("{", "").expect_err("syntax"),
        DeckError::InvalidRequest
    );
    assert_eq!(
        decide_json(r#"{"surfaces":[{"key":"a","unknown":1}]}"#, "").expect_err("field"),
        DeckError::InvalidRequest
    );
    assert_eq!(
        decide_json("{}", r#"{"pair_bps":0}"#).expect_err("config"),
        DeckError::InvalidConfig
    );
    let big = format!(r#"{{"surfaces":[],"pad":"{}"}}"#, "x".repeat(70_000));
    assert_eq!(
        decide_json(&big, "").expect_err("size"),
        DeckError::InputTooLarge
    );
}

#[test]
fn json_roundtrip_is_stable() {
    let raw = r#"{"surfaces":[{"key":"w","widget":"w","age_ms":1,"idle_ms":99999}],"incoming":{"visual":false}}"#;
    let a = decide_json(raw, "").expect("a");
    let b = decide_json(raw, "").expect("b");
    assert_eq!(a, b);
    assert!(a.contains("\"answer\":\"caption\""));
}

#[test]
fn stage_does_not_use_a_split_slot() {
    let out = run(r#"{"surfaces":[
        {"key":"stage","widget":"stage:forecast","category":"info","entities":["x"],"age_ms":1,"idle_ms":99999,"stage":true,"fullscreen":true},
        {"key":"a","widget":"a","category":"info","entities":["x"],"age_ms":1,"idle_ms":99999},
        {"key":"b","widget":"b","category":"info","entities":["x"],"age_ms":1,"idle_ms":99999}],
        "incoming":{"arrivals":[{"widget":"n","category":"info","entities":["x"]}],"visual":true}}"#);
    assert!(out.close.is_empty());
    assert_eq!(out.keep.len(), 3);
}
