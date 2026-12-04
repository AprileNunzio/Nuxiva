#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{Value, json};

use crate::kicad::build;

fn board() -> Value {
    json!({
        "title": "Luce di prova",
        "board": {"width_mm": 30, "height_mm": 20},
        "parts": [
            {"ref": "J1", "value": "alimentazione", "at": [5, 10], "pads": [
                {"number": "1", "at": [0, 0], "size": [2, 2], "shape": "circle", "drill": 1.0},
                {"number": "2", "at": [0, 3], "size": [2, 2], "shape": "circle", "drill": 1.0}]},
            {"ref": "R1", "value": "330", "at": [15, 7], "pads": [
                {"number": "1", "at": [-1.5, 0], "size": [1.2, 1.4]},
                {"number": "2", "at": [1.5, 0], "size": [1.2, 1.4]}]},
            {"ref": "D1", "value": "LED", "at": [24, 7], "pads": [
                {"number": "1", "at": [-1.5, 0], "size": [1.2, 1.4]},
                {"number": "2", "at": [1.5, 0], "size": [1.2, 1.4]}]}
        ],
        "nets": [
            {"name": "VCC", "pins": ["J1.1", "R1.1"]},
            {"name": "LED_A", "pins": ["R1.2", "D1.1"]},
            {"name": "GND", "pins": ["J1.2", "D1.2"]}
        ],
        "tracks": [
            {"net": "LED_A", "from": [16.5, 7], "to": [22.5, 7], "width_mm": 0.3}
        ]
    })
}

fn run(value: &Value) -> Result<(String, Value), String> {
    build(&value.to_string())
        .map(|b| (b.file, serde_json::from_str(&b.report).unwrap()))
        .map_err(crate::error::EngError::code)
}

#[test]
fn parentheses_balance_and_sections_exist() {
    let (file, report) = run(&board()).unwrap();
    let mut depth = 0i64;
    let mut quoted = false;
    for c in file.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            _ => {}
        }
        assert!(depth >= 0);
    }
    assert_eq!(depth, 0);
    assert!(file.starts_with("(kicad_pcb (version 20221018)"));
    assert_eq!(file.matches("(footprint ").count(), 3);
    assert_eq!(file.matches("(gr_line ").count(), 4);
    assert_eq!(file.matches("(segment ").count(), 1);
    assert!(file.contains("(net 2 \"LED_A\")"));
    assert!(file.contains("thru_hole circle"));
    assert_eq!(report["pads"], 6);
    assert_eq!(report["pads_outside_board"], json!([]));
}

#[test]
fn bad_references_are_refused() {
    let mut value = board();
    value["nets"][0]["pins"] = json!(["J1.1", "X9.1"]);
    assert_eq!(run(&value).unwrap_err(), "eng_unknown_pin");
    let mut value = board();
    value["nets"][1]["pins"] = json!(["J1.1", "D1.1"]);
    assert_eq!(run(&value).unwrap_err(), "eng_bad_pins");
    let mut value = board();
    value["parts"][1]["ref"] = json!("J1");
    assert_eq!(run(&value).unwrap_err(), "eng_bad_ref");
    let mut value = board();
    value["tracks"][0]["net"] = json!("NOPE");
    assert_eq!(run(&value).unwrap_err(), "eng_unknown_net");
}

#[test]
fn injection_and_bad_values_are_refused() {
    let mut value = board();
    value["parts"][0]["ref"] = json!("J1\") (evil");
    assert_eq!(run(&value).unwrap_err(), "eng_bad_ref");
    let mut value = board();
    value["parts"][0]["value"] = json!("a\"b");
    assert_eq!(run(&value).unwrap_err(), "eng_bad_value");
    let mut value = board();
    value["parts"][0]["pads"][0]["drill"] = json!(5.0);
    assert_eq!(run(&value).unwrap_err(), "eng_bad_drill");
    let mut value = board();
    value["parts"][0]["side"] = json!("bottom");
    assert_eq!(run(&value).unwrap_err(), "eng_bad_side");
    let mut value = board();
    value["board"]["width_mm"] = json!(9999);
    assert_eq!(run(&value).unwrap_err(), "eng_bad_width_mm");
}

#[test]
fn pads_outside_the_board_are_reported() {
    let mut value = board();
    value["parts"][2]["at"] = json!([29.5, 7]);
    let (_, report) = run(&value).unwrap();
    assert_eq!(report["pads_outside_board"], json!(["D1.2"]));
}

#[test]
fn rotation_moves_pads() {
    let mut value = board();
    value["parts"][2]["at"] = json!([24, 2]);
    value["parts"][2]["rot"] = json!(90);
    let (_, report) = run(&value).unwrap();
    assert_eq!(report["pads_outside_board"], json!([]));
}

#[test]
fn dump_for_external_validation() {
    if let Ok(path) = std::env::var("NUXIVA_KICAD_DUMP") {
        std::fs::write(path, run(&board()).unwrap().0).unwrap();
    }
}
