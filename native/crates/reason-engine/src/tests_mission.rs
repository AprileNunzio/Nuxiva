use reason_mission::{Breach, Contract, Verdict};
use reason_plan::parse;
use serde_json::json;

use crate::tests::engine;
use crate::{mission_admit, mission_judge};

fn contract(effects: &[&str], scope: &[&str], criteria: &[(&str, &str)]) -> Contract {
    Contract::parse(
        &json!({
            "max_steps": 4,
            "wall_ms": 60000,
            "effects": effects,
            "scope": scope,
            "criteria": criteria.iter().map(|(c, p)| json!({"capability": c, "proof": p})).collect::<Vec<_>>(),
        })
        .to_string(),
    )
    .expect("contract")
}

fn plan(args: &serde_json::Value) -> reason_plan::Plan {
    parse(
        &json!({"steps":[
            {"id":"forecast","capability":"weather.forecast","args":args},
            {"id":"mail","capability":"email.send","args":{}}
        ]})
        .to_string(),
    )
    .expect("plan")
}

#[test]
fn outside_effects_are_refused_by_a_read_only_contract() {
    let engine = engine();
    let read_only = contract(&["read"], &[], &[]);
    assert_eq!(
        mission_admit(&engine, &read_only, &plan(&json!({}))),
        Some(Breach::Effect(1))
    );
}

#[test]
fn a_contract_allowing_both_effects_admits_the_plan() {
    let engine = engine();
    let open = contract(&["read", "send_external"], &[], &[]);
    assert_eq!(mission_admit(&engine, &open, &plan(&json!({}))), None);
}

#[test]
fn path_shaped_literals_must_stay_in_scope() {
    let engine = engine();
    let open = contract(&["read", "send_external"], &["/data/docs"], &[]);
    let outside = plan(&json!({"city":{"from":"literal","value":"/etc/passwd"}}));
    assert_eq!(
        mission_admit(&engine, &open, &outside),
        Some(Breach::Path(0))
    );
    let inside = plan(&json!({"city":{"from":"literal","value":"/data/docs/a"}}));
    assert_eq!(mission_admit(&engine, &open, &inside), None);
    let plain = plan(&json!({"city":{"from":"literal","value":"Roma"}}));
    assert_eq!(mission_admit(&engine, &open, &plain), None);
}

#[test]
fn judge_uses_the_proof_of_done_steps_only() {
    let c = contract(&["read"], &[], &[("weather.forecast", "verified")]);
    let p = plan(&json!({}));
    let step = |s: &str, e: &str| vec![("forecast".to_owned(), s.to_owned(), e.to_owned())];
    assert_eq!(
        mission_judge(&c, &p, &step("done", "verified")),
        Verdict::Met
    );
    assert_eq!(
        mission_judge(&c, &p, &step("done", "unverified")),
        Verdict::Unmet(vec![0])
    );
    assert_eq!(
        mission_judge(&c, &p, &step("failed", "verified")),
        Verdict::Unmet(vec![0])
    );
}
