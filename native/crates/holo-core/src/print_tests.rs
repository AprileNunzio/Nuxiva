#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used
)]

use serde_json::{Value, json};

use crate::print::{export, export_step};
use crate::{HoloError, prepare};

fn scene(parts: &Value) -> String {
    prepare(&json!({"title": "Prova", "parts": parts}).to_string()).unwrap()
}

fn shapes() -> Value {
    json!([
        {"name": "scatola", "shape": "box", "size": [10, 4, 6], "position": [0, 0, 0], "color": "#ff0000"},
        {"name": "cilindro", "shape": "cylinder", "radius": 2, "height": 8, "position": [12, 0, 0], "color": "#00ff00"},
        {"name": "cono", "shape": "cone", "radius": 2, "height": 6, "position": [20, 0, 0]},
        {"name": "sfera", "shape": "sphere", "radius": 3, "position": [0, 10, 0]},
        {"name": "capsula", "shape": "capsule", "radius": 1.5, "height": 7, "position": [8, 10, 0]},
        {"name": "toro", "shape": "torus", "radius": 4, "tube": 0.3, "position": [16, 10, 0]},
        {"name": "cuneo", "shape": "wedge", "size": [4, 4, 4], "position": [24, 10, 0]},
        {"name": "vaso", "shape": "lathe", "profile": [[0, -3], [2, -3], [2.5, 0], [1, 3], [0, 3]], "height": 6, "position": [0, 20, 0]},
        {"name": "piastra", "shape": "extrude", "profile": [[-3, -2], [3, -2], [3, 1], [0, 3], [-3, 1]], "height": 1, "position": [10, 20, 0]},
        {"name": "molla", "shape": "helix", "radius": 2, "height": 8, "tube": 0.12, "position": [20, 20, 0]},
        {"name": "ruotata", "shape": "box", "size": [6, 2, 2], "position": [0, 30, 0], "rotation": [20, 35, 50]}
    ])
}

fn report(out: &crate::print::Export) -> Value {
    serde_json::from_str(&out.report).unwrap()
}

#[test]
fn every_primitive_becomes_a_closed_solid() {
    let out = export(&scene(&shapes()), 150.0, true).unwrap();
    let rep = report(&out);
    assert_eq!(rep["failed"], json!([]), "{rep}");
    assert_eq!(rep["printable"], true);
    assert_eq!(rep["parts_exported"], 11);
    assert!(rep["volume_cm3_upper_bound"].as_f64().unwrap() > 0.0);
}

#[test]
fn package_is_a_valid_zip_with_the_three_required_files() {
    let out = export(&scene(&shapes()), 100.0, true).unwrap();
    let b = &out.bytes;
    assert_eq!(&b[..4], b"PK\x03\x04");
    let tail = &b[b.len() - 22..];
    assert_eq!(&tail[..4], b"PK\x05\x06");
    assert_eq!(u16::from_le_bytes([tail[10], tail[11]]), 3);
    let text = String::from_utf8_lossy(b);
    for name in ["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"] {
        assert!(text.contains(name), "{name}");
    }
    assert!(text.contains("unit=\"millimeter\""));
    assert!(text.contains("displaycolor=\"#FF0000FF\""));
    assert!(text.contains("<item objectid=\"2\"/>"));
}

#[test]
fn crc_matches_the_standard_check_value() {
    assert_eq!(crate::print::crc32_for_tests(b"123456789"), 0xCBF4_3926);
}

#[test]
fn size_follows_the_requested_extent_and_sits_on_the_bed() {
    let one = scene(
        &json!([{"name": "blocco", "shape": "box", "size": [10, 4, 6], "position": [0, 0, 0]}]),
    );
    let rep = report(&export(&one, 80.0, true).unwrap());
    let size: Vec<f64> = rep["size_mm"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert!(
        (size.iter().copied().fold(0.0, f64::max) - 80.0).abs() < 0.2,
        "{size:?}"
    );
    assert!(rep["volume_cm3_upper_bound"].as_f64().unwrap() > 0.0);
}

#[test]
fn hypothesis_parts_are_left_out_unless_asked() {
    let parts = json!([
        {"name": "scocca", "shape": "box", "size": [6, 4, 4], "position": [0, 0, 0]},
        {"name": "motore", "shape": "cylinder", "radius": 1, "height": 3, "position": [0, 0, 0], "hypothesis": true}
    ]);
    let s = scene(&parts);
    let without = report(&export(&s, 60.0, false).unwrap());
    assert_eq!(
        (
            without["parts_exported"].clone(),
            without["skipped_hypothesis"].clone()
        ),
        (json!(1), json!(1))
    );
    assert_eq!(
        report(&export(&s, 60.0, true).unwrap())["parts_exported"],
        2
    );
}

#[test]
fn bad_inputs_and_unsolvable_shapes_are_reported() {
    let s = scene(&shapes());
    for extent in [0.0, -5.0, f64::NAN, 5000.0] {
        assert_eq!(export(&s, extent, true).unwrap_err(), HoloError::BadModel);
    }
    assert_eq!(export("{", 10.0, true).unwrap_err(), HoloError::BadJson);
    assert_eq!(
        export("{\"parts\":[]}", 10.0, true).unwrap_err(),
        HoloError::NoParts
    );
    let bowtie = scene(&json!([
        {"name": "farfalla", "shape": "extrude", "profile": [[-3, -3], [3, 3], [3, -3], [-3, 3]], "height": 1, "position": [0, 0, 0]},
        {"name": "ok", "shape": "box", "size": [2, 2, 2], "position": [0, 0, 0]}
    ]));
    let rep = report(&export(&bowtie, 50.0, true).unwrap());
    assert_eq!(rep["printable"], false);
    assert_eq!(rep["failed"][0]["name"], "farfalla");
}

#[test]
fn names_are_escaped_in_the_model() {
    let s = scene(
        &json!([{"name": "x", "label": "a&b\"c", "shape": "box", "size": [2, 2, 2], "position": [0, 0, 0]}]),
    );
    let out = export(&s, 20.0, true).unwrap();
    let text = String::from_utf8_lossy(&out.bytes);
    assert!(!text.contains("a&b\"c"));
}

fn step_text(parts: &Value, hypothesis: bool) -> String {
    String::from_utf8(export_step(&scene(parts), 150.0, hypothesis).unwrap().bytes).unwrap()
}

#[test]
fn step_has_valid_structure_and_resolved_references() {
    let text = step_text(&shapes(), true);
    assert!(text.starts_with("ISO-10303-21;"));
    assert!(text.trim_end().ends_with("END-ISO-10303-21;"));
    let data = text.split("DATA;\n").nth(1).unwrap();
    let ids: Vec<usize> = data
        .lines()
        .filter_map(|l| l.strip_prefix('#')?.split('=').next()?.parse().ok())
        .collect();
    assert!(!ids.is_empty());
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(*id, i + 1);
    }
    for line in data.lines().filter(|l| l.starts_with('#')) {
        let body = line.split_once('=').unwrap().1;
        for reference in body.split('#').skip(1) {
            let n: usize = reference
                .chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .unwrap();
            assert!(n >= 1 && n <= ids.len(), "{line}");
        }
    }
    assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 11);
    assert_eq!(text.matches("CLOSED_SHELL(").count(), 11);
    assert!(text.contains("COLOUR_RGB('',1.000000,0.000000,0.000000)"));
}

#[test]
fn step_skips_hypothesis_parts_unless_requested() {
    let parts = json!([
        {"name": "vero", "shape": "box", "size": [4, 4, 4], "position": [0, 0, 0]},
        {"name": "ipotesi", "shape": "box", "size": [2, 2, 2], "position": [6, 0, 0], "hypothesis": true}
    ]);
    assert_eq!(
        step_text(&parts, false)
            .matches("MANIFOLD_SOLID_BREP(")
            .count(),
        1
    );
    assert_eq!(
        step_text(&parts, true)
            .matches("MANIFOLD_SOLID_BREP(")
            .count(),
        2
    );
}

#[test]
fn step_escapes_quotes_in_names() {
    let parts = json!([{"name": "it's", "shape": "box", "size": [4, 4, 4], "position": [0, 0, 0]}]);
    assert!(step_text(&parts, true).contains("MANIFOLD_SOLID_BREP('it''s'"));
}

#[test]
fn step_dump_for_external_validation() {
    if let Ok(path) = std::env::var("NUXIVA_STEP_DUMP") {
        std::fs::write(path, step_text(&shapes(), true)).unwrap();
    }
}
