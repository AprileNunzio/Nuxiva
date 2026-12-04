#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used
)]

use serde_json::{Value, json};

use crate::{HoloError, bom, prepare};

fn scene() -> String {
    let raw = json!({"title": "Telaio", "parts": [
        {"name": "vite 1", "shape": "cylinder", "radius": 1, "height": 6, "position": [0, 0, 0], "group": "fissaggi", "metal": true, "color": "#aaaaaa"},
        {"name": "vite 2", "shape": "cylinder", "radius": 1, "height": 6, "position": [10, 0, 0], "group": "fissaggi", "metal": true, "color": "#aaaaaa"},
        {"name": "piastra", "shape": "box", "size": [20, 2, 10], "position": [5, 4, 0], "group": "struttura"}
    ]});
    prepare(&raw.to_string()).unwrap()
}

#[test]
fn identical_parts_are_grouped_with_quantity() {
    let out: Value = serde_json::from_str(&bom::build(&scene(), 200.0).unwrap()).unwrap();
    assert_eq!(out["total_parts"], 3);
    let groups = out["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    let fissaggi = groups.iter().find(|g| g["group"] == "fissaggi").unwrap();
    assert_eq!(fissaggi["items"].as_array().unwrap().len(), 1);
    assert_eq!(fissaggi["items"][0]["qty"], 2);
    assert_eq!(fissaggi["items"][0]["material_hint"], "metallic");
    assert_eq!(fissaggi["items"][0]["provenance"], "estimated");
}

#[test]
fn dimensions_follow_the_requested_extent() {
    let small: Value = serde_json::from_str(&bom::build(&scene(), 100.0).unwrap()).unwrap();
    let big: Value = serde_json::from_str(&bom::build(&scene(), 200.0).unwrap()).unwrap();
    let pick = |v: &Value| {
        let groups = v["groups"].as_array().unwrap();
        let g = groups.iter().find(|g| g["group"] == "struttura").unwrap();
        g["items"][0]["bbox_mm"][0].as_f64().unwrap()
    };
    assert!((pick(&big) / pick(&small) - 2.0).abs() < 0.05);
}

#[test]
fn bad_input_is_rejected() {
    assert_eq!(bom::build(&scene(), 0.0).unwrap_err(), HoloError::BadModel);
    assert_eq!(
        bom::build(&scene(), f64::NAN).unwrap_err(),
        HoloError::BadModel
    );
    assert_eq!(bom::build("{", 10.0).unwrap_err(), HoloError::BadJson);
    assert_eq!(
        bom::build("{\"parts\":[]}", 10.0).unwrap_err(),
        HoloError::NoParts
    );
    let huge = "x".repeat(crate::MAX_INPUT + 1);
    assert_eq!(bom::build(&huge, 10.0).unwrap_err(), HoloError::TooLarge);
}

#[test]
fn hypothesis_parts_are_flagged_and_never_merged_with_certain_ones() {
    let raw = json!({"parts": [
        {"name": "scocca", "shape": "box", "size": [4, 2, 2], "position": [0, 0, 0]},
        {"name": "motore", "shape": "box", "size": [4, 2, 2], "position": [0, 0, 0], "hypothesis": true}
    ]});
    let out: Value =
        serde_json::from_str(&bom::build(&prepare(&raw.to_string()).unwrap(), 100.0).unwrap())
            .unwrap();
    let items = out["groups"][0]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert!(
        items
            .iter()
            .any(|i| i["hypothesis"] == true && i["provenance"] == "hypothesis")
    );
    assert!(
        items
            .iter()
            .any(|i| i["hypothesis"] == false && i["provenance"] == "estimated")
    );
}
