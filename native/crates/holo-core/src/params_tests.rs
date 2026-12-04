#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used
)]

use serde_json::{Value, json};

use crate::params::resolve;
use crate::{HoloError, prepare};

fn resolved(input: &Value) -> Value {
    resolve(input)
        .map(std::borrow::Cow::into_owned)
        .unwrap_or(Value::Null)
}

#[test]
fn expressions_use_params_and_derived_values_in_order() {
    let out = resolved(
        &json!({"params": {"w": 40, "t": 2.5}, "derived": [["h", "w / 2 + 3"], ["r", "sqrt(h^2 - 4) "]],
        "parts": [{"name": "w", "shape": "box", "size": ["w", "h", "t * 2"], "position": [0, "-h", "max(t, 1)"]}]}),
    );
    let part = &out["parts"][0];
    assert_eq!(part["name"], "w");
    assert_eq!(part["size"], json!([40.0, 23.0, 5.0]));
    assert_eq!(part["position"], json!([0, -23.0, 2.5]));
}

#[test]
fn changing_a_parameter_resizes_the_scene() {
    let build = |width: f64| {
        let scene: Value = serde_json::from_str(
            &prepare(
                &json!({"params": {"w": width}, "parts": [
                {"name": "a", "shape": "box", "size": ["w", 10, 10], "position": [0, 0, 0]},
                {"name": "b", "shape": "box", "size": [10, 10, 10], "position": ["w", 0, 0]}]})
                .to_string(),
            )
            .unwrap(),
        )
        .unwrap();
        scene["parts"][0]["half"][0].as_f64().unwrap()
            / scene["parts"][0]["half"][1].as_f64().unwrap()
    };
    assert!((build(40.0) / build(20.0) - 2.0).abs() < 0.01);
}

#[test]
fn unsafe_or_broken_expressions_are_refused_or_left_as_text() {
    for bad in [
        "1/0",
        "w ** 2",
        "unknown_name + 1",
        "((((((((((((((((((((((((((((((((((((1))))))))))))))))))))))))))))))))))",
        "9^9^9^9",
    ] {
        let out = resolved(
            &json!({"params": {"w": 1}, "parts": [{"shape": "box", "size": [bad, 1, 1]}]}),
        );
        assert_eq!(out["parts"][0]["size"][0], json!(bad), "{bad}");
    }
    let input = json!({"params": {"pi": 3}, "parts": []});
    assert!(matches!(resolve(&input), Err(HoloError::BadParam)));
    let input = json!({"params": "x", "parts": []});
    assert!(matches!(resolve(&input), Err(HoloError::BadParam)));
    let input = json!({"derived": [["a", "zz + 1"]], "parts": []});
    assert!(matches!(resolve(&input), Err(HoloError::BadParam)));
}

#[test]
fn scenes_without_parameters_are_not_copied() {
    let input = json!({"parts": [{"shape": "box"}]});
    assert!(matches!(resolve(&input), Ok(std::borrow::Cow::Borrowed(_))));
}
