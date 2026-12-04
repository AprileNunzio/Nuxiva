use capability_registry::Role;
use reason_plan::parse;
use reason_replan::Tracker;
use serde_json::json;

use crate::tests::{USER, engine, raw_goal};
use crate::{Engine, Prepared, Replan, Verdict, replan_decide};

fn plan() -> reason_plan::Plan {
    parse(
        &json!({"steps":[
            {"id":"forecast","capability":"weather.forecast","args":{"city":{"from":"entity","role":"city"}}},
            {"id":"mail","capability":"email.send","args":{}}
        ]})
        .to_string(),
    )
    .expect("plan")
}

fn statuses(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

#[test]
fn nothing_failed_means_nothing_to_do() {
    let engine = engine();
    let mut tracker = Tracker::new();
    let out = replan_decide(
        &engine,
        &plan(),
        &statuses(&[("forecast", "done"), ("mail", "skipped")]),
        &mut tracker,
    );
    assert_eq!(out, Replan::Nothing);
}

#[test]
fn a_failed_read_only_run_replans() {
    let engine = engine();
    let mut tracker = Tracker::new();
    let out = replan_decide(
        &engine,
        &plan(),
        &statuses(&[("forecast", "failed")]),
        &mut tracker,
    );
    assert_eq!(out, Replan::Again { exclude: vec![] });
}

#[test]
fn never_replans_after_an_outside_action_ran() {
    let engine = engine();
    let mut tracker = Tracker::new();
    let out = replan_decide(
        &engine,
        &plan(),
        &statuses(&[("mail", "done"), ("forecast", "failed")]),
        &mut tracker,
    );
    assert_eq!(out, Replan::Stop("effects_done"));
}

#[test]
fn uncertain_outcomes_go_to_the_human() {
    let engine = engine();
    let mut tracker = Tracker::new();
    let out = replan_decide(
        &engine,
        &plan(),
        &statuses(&[("forecast", "indeterminate")]),
        &mut tracker,
    );
    assert_eq!(out, Replan::Human);
}

#[test]
fn repeated_idea_excludes_the_capability_and_the_prompt_obeys() {
    let mut engine = engine();
    let mut tracker = Tracker::new();
    let failed = statuses(&[("forecast", "failed")]);
    replan_decide(&engine, &plan(), &failed, &mut tracker);
    let Replan::Again { exclude } = replan_decide(&engine, &plan(), &failed, &mut tracker) else {
        panic!("expected a replan");
    };
    assert_eq!(exclude, vec!["weather.forecast".to_owned()]);
    let goal = Engine::goal(&raw_goal(), USER).expect("goal");
    let Prepared::Ask(request) = engine.prepare_excluding(&goal, USER, Role::Guest, 0, &exclude)
    else {
        panic!("expected a prompt");
    };
    assert!(
        !request
            .capabilities
            .contains(&"weather.forecast".to_owned())
    );
    let verdict = engine.accept_excluding(
        &goal,
        USER,
        Role::Guest,
        &json!({"steps":[{"id":"f","capability":"weather.forecast","args":{"city":{"from":"entity","role":"city"}}}]}).to_string(),
        &request.capabilities,
        0,
        &exclude,
    );
    assert!(matches!(
        verdict,
        Verdict::Retry { .. } | Verdict::Rejected(_)
    ));
}

#[test]
fn forgetting_drops_the_cached_plan() {
    let mut engine = engine();
    let goal = Engine::goal(&raw_goal(), USER).expect("goal");
    let Prepared::Ask(request) = engine.prepare(&goal, USER, Role::Guest, 0) else {
        panic!("expected a prompt");
    };
    let Verdict::Accepted(checked) = engine.accept(
        &goal,
        USER,
        Role::Guest,
        &json!({"steps":[{"id":"f","capability":"weather.forecast","args":{"city":{"from":"entity","role":"city"}}}]}).to_string(),
        &request.capabilities,
        0,
    ) else {
        panic!("expected acceptance");
    };
    engine.remember(&goal, &checked, 1);
    engine.forget(&goal);
    assert!(matches!(
        engine.prepare(&goal, USER, Role::Guest, 2),
        Prepared::Ask(_)
    ));
}
