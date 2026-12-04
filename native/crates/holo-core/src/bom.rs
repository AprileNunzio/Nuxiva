use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::error::{HoloError, HoloResult};

const MAX_EXTENT_MM: f64 = 1_000_000.0;
const GRID: f64 = 0.01;

type Key = (String, String, [i64; 3], String, String, bool);
type Bucket = (Vec<String>, String, [f64; 3]);

fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&Value::Null)
}

fn axis(value: &Value, key: &str, index: usize) -> f64 {
    num(at(value, key).get(index).unwrap_or(&Value::Null))
}

fn num(value: &Value) -> f64 {
    value.as_f64().filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn quantized(value: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    {
        (value / GRID).round() as i64
    }
}

fn finish(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn material(part: &Value) -> &'static str {
    if part.get("soft").and_then(Value::as_bool).unwrap_or(false) {
        "soft"
    } else if num(at(part, "metal")) >= 0.5 {
        "metallic"
    } else {
        "solid"
    }
}

pub fn build(scene_json: &str, extent_mm: f64) -> HoloResult<String> {
    if scene_json.len() > crate::MAX_INPUT {
        return Err(HoloError::TooLarge);
    }
    if !extent_mm.is_finite() || extent_mm <= 0.0 || extent_mm > MAX_EXTENT_MM {
        return Err(HoloError::BadModel);
    }
    let scene: Value = serde_json::from_str(scene_json).map_err(|_| HoloError::BadJson)?;
    let parts = scene
        .get("parts")
        .and_then(Value::as_array)
        .filter(|p| !p.is_empty())
        .ok_or(HoloError::NoParts)?;
    let radius = num(at(&scene, "radius")).max(f64::EPSILON);
    let scale = extent_mm / (2.0 * radius);
    let mut buckets: BTreeMap<Key, Bucket> = BTreeMap::new();
    for part in parts {
        let half = [
            axis(part, "half", 0),
            axis(part, "half", 1),
            axis(part, "half", 2),
        ];
        let key = (
            text(part, "group"),
            text(part, "shape"),
            [quantized(half[0]), quantized(half[1]), quantized(half[2])],
            text(part, "color"),
            material(part).to_owned(),
            at(part, "hypothesis").as_bool().unwrap_or(false),
        );
        let entry = buckets
            .entry(key)
            .or_insert_with(|| (Vec::new(), text(part, "info"), half));
        entry.0.push(text(part, "name"));
    }
    let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut total = 0usize;
    for (index, ((group, shape, _, color, material, hypothesis), (names, info, half))) in
        buckets.into_iter().enumerate()
    {
        total = total.saturating_add(names.len());
        let dims: Vec<f64> = half.iter().map(|h| finish(h * 2.0 * scale)).collect();
        groups.entry(group).or_default().push(json!({
            "id": format!("P{:03}", index.saturating_add(1)),
            "shape": shape,
            "qty": names.len(),
            "names": names,
            "info": info,
            "color": color,
            "material_hint": material,
            "bbox_mm": dims,
            "hypothesis": hypothesis,
            "provenance": if hypothesis { "hypothesis" } else { "estimated" },
        }));
    }
    let report = json!({
        "title": text(&scene, "title"),
        "total_parts": total,
        "extent_mm": extent_mm,
        "groups": groups.into_iter().map(|(name, items)| json!({"group": name, "items": items})).collect::<Vec<_>>(),
        "notes": ["bbox_mm and material_hint are visual estimates from the model, not engineering data"],
    });
    serde_json::to_string(&report).map_err(|_| HoloError::BadJson)
}
