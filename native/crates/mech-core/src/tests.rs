#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]

use serde_json::{Value, json};

use crate::{MechError, evaluate};

fn run(input: &Value) -> Value {
    let out = evaluate(&input.to_string());
    assert!(out.is_ok(), "{out:?}");
    serde_json::from_str(&out.unwrap_or_default()).unwrap_or(Value::Null)
}

fn check(report: &Value, id: &str) -> Value {
    report["checks"]
        .as_array()
        .and_then(|list| list.iter().find(|c| c["id"] == id))
        .cloned()
        .unwrap_or(Value::Null)
}

fn close(a: &Value, expected: f64, tolerance: f64) {
    let value = a.as_f64().unwrap_or(f64::NAN);
    assert!(
        (value - expected).abs() <= tolerance,
        "{value} != {expected}"
    );
}

fn cantilever() -> Value {
    json!({"kind": "beam", "material": "steel_s235", "support": "cantilever", "length_mm": 500, "deflection_ratio": 100,
        "section": {"shape": "rectangle", "width_mm": 20, "height_mm": 40}, "load": {"type": "point", "value_n": 1000}})
}

#[test]
fn cantilever_point_load_matches_the_textbook() {
    let report = run(&cantilever());
    close(&check(&report, "bending_stress")["value"], 93.75, 0.01);
    close(&check(&report, "deflection")["value"], 1.860, 0.005);
    close(
        &check(&report, "safety_factor")["value"],
        235.0 / 93.75,
        0.001,
    );
    assert_eq!(report["verdict"], "pass");
    assert_eq!(report["provenance"], "calculated");
    assert_eq!(report["review_required"], true);
}

#[test]
fn simply_supported_round_bar_matches_the_textbook() {
    let report = run(
        &json!({"kind": "beam", "material": "steel_s235", "support": "simply_supported", "length_mm": 1000,
        "section": {"shape": "circle", "diameter_mm": 20}, "load": {"type": "point", "value_n": 500}}),
    );
    close(&check(&report, "bending_stress")["value"], 159.15, 0.01);
    close(&check(&report, "deflection")["value"], 6.316, 0.005);
}

#[test]
fn uniform_loads_use_their_own_formulas() {
    let simple = run(
        &json!({"kind": "beam", "material": "steel_s235", "support": "simply_supported", "length_mm": 2000,
        "section": {"shape": "rectangle", "width_mm": 50, "height_mm": 100}, "load": {"type": "uniform", "value_n_per_mm": 2}}),
    );
    close(&check(&simple, "bending_stress")["value"], 12.0, 0.001);
    close(
        &check(&simple, "deflection")["value"],
        5.0 * 4000.0 * 8.0e9 / (384.0 * 210_000.0 * 4_166_666.666_7),
        0.001,
    );
    let arm = run(
        &json!({"kind": "beam", "material": "aluminium_6061_t6", "support": "cantilever", "length_mm": 1000,
        "section": {"shape": "hollow_circle", "diameter_mm": 40, "wall_mm": 3}, "load": {"type": "uniform", "value_n_per_mm": 0.1}}),
    );
    assert!(
        check(&arm, "bending_stress")["value"]
            .as_f64()
            .unwrap_or(0.0)
            > 0.0
    );
}

#[test]
fn overload_fails_and_a_tight_margin_is_marginal() {
    let mut heavy = cantilever();
    heavy["load"]["value_n"] = json!(5000);
    assert_eq!(run(&heavy)["verdict"], "fail");
    let mut near = cantilever();
    near["safety_target"] = json!(2.4);
    assert_eq!(run(&near)["verdict"], "marginal");
}

#[test]
fn safety_critical_work_is_never_declared_fine() {
    let mut risky = cantilever();
    risky["application"] = json!("safety_critical");
    let report = run(&risky);
    assert_eq!(report["verdict"], "refer_to_professional");
    assert_eq!(report["review_required"], true);
    let mut demo = cantilever();
    demo["application"] = json!("demonstration");
    assert_eq!(run(&demo)["review_required"], false);
}

#[test]
fn bolt_capacities_follow_the_standard_formulas() {
    let report = run(
        &json!({"kind": "bolt_group", "size": "M10", "class": "8.8", "count": 1, "shear_n": 1000,
        "tension_n": 1000, "safety_target": 1.0}),
    );
    close(&check(&report, "bolt_shear")["limit"], 22_272.0, 0.5);
    close(&check(&report, "bolt_tension")["limit"], 33_408.0, 0.5);
    close(
        &check(&report, "bolt_interaction")["value"],
        1000.0 / 22_272.0 + 1000.0 / (1.4 * 33_408.0),
        1e-6,
    );
    assert_eq!(report["verdict"], "pass");
}

#[test]
fn bolt_load_is_shared_and_double_shear_doubles_capacity() {
    let single = run(
        &json!({"kind": "bolt_group", "size": "M8", "class": "8.8", "count": 4, "shear_n": 40_000,
        "tension_n": 0, "safety_target": 1.0}),
    );
    close(&check(&single, "bolt_shear")["value"], 10_000.0, 1e-6);
    let double = run(
        &json!({"kind": "bolt_group", "size": "M8", "class": "8.8", "count": 4, "shear_n": 40_000,
        "tension_n": 0, "safety_target": 1.0, "shear_planes": 2}),
    );
    close(
        &check(&double, "bolt_shear")["limit"],
        2.0 * check(&single, "bolt_shear")["limit"]
            .as_f64()
            .unwrap_or(0.0),
        1e-6,
    );
}

#[test]
fn hostile_or_unphysical_inputs_are_rejected() {
    let bad = |input: Value| evaluate(&input.to_string());
    assert_eq!(bad(json!({"kind": "x"})), Err(MechError::BadKind));
    assert_eq!(evaluate("{"), Err(MechError::BadJson));
    assert_eq!(evaluate(&"x".repeat(70_000)), Err(MechError::TooLarge));
    let mut zero = cantilever();
    zero["length_mm"] = json!(0);
    assert!(matches!(bad(zero), Err(MechError::BadField("length_mm"))));
    let mut huge = cantilever();
    huge["section"]["width_mm"] = json!(1e30);
    assert!(bad(huge).is_err());
    let mut unknown = cantilever();
    unknown["material"] = json!("unobtainium");
    assert_eq!(bad(unknown), Err(MechError::UnknownMaterial));
    let mut thin = json!({"kind": "beam", "material": "steel_s235", "support": "cantilever", "length_mm": 100,
        "section": {"shape": "hollow_circle", "diameter_mm": 10, "wall_mm": 6}, "load": {"type": "point", "value_n": 1}});
    assert!(bad(thin.clone()).is_err());
    thin["section"]["wall_mm"] = json!(1);
    assert!(bad(thin).is_ok());
    assert_eq!(
        bad(
            json!({"kind": "bolt_group", "size": "M99", "class": "8.8", "count": 1, "shear_n": 1, "tension_n": 1})
        ),
        Err(MechError::UnknownFastener)
    );
    assert!(bad(json!({"kind": "bolt_group", "size": "M8", "class": "8.8", "count": 0, "shear_n": 1, "tension_n": 1})).is_err());
    let mut nan = cantilever();
    nan["load"]["value_n"] = json!(-5);
    assert!(bad(nan).is_err());
}
