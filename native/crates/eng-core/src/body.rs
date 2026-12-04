use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, list, number, optional, text};
use crate::report::{Report, check_max, finish, put};

struct Segment {
    id: &'static str,
    fraction: f64,
}

const SEGMENTS: [Segment; 8] = [
    Segment {
        id: "head",
        fraction: 0.081,
    },
    Segment {
        id: "trunk",
        fraction: 0.497,
    },
    Segment {
        id: "upper_arm",
        fraction: 0.028,
    },
    Segment {
        id: "forearm",
        fraction: 0.016,
    },
    Segment {
        id: "hand",
        fraction: 0.006,
    },
    Segment {
        id: "thigh",
        fraction: 0.100,
    },
    Segment {
        id: "shank",
        fraction: 0.0465,
    },
    Segment {
        id: "foot",
        fraction: 0.0145,
    },
];
const MAX_WORN: usize = 32;

pub fn evaluate(raw: &Value) -> EngResult<Report> {
    let body = number(raw, "body_mass_kg", (20.0, 300.0))?;
    let suit = number(raw, "suit_mass_kg", (0.0, 1000.0))?;
    let total_limit = optional(raw, "max_total_ratio", (0.01, 2.0), 0.3)?;
    let segment_limit = optional(raw, "max_segment_ratio", (0.01, 5.0), 0.5)?;
    let mut checks = vec![check_max(
        "suit_to_body_mass_ratio",
        suit / body,
        "ratio",
        total_limit,
    )];
    let mut values = Map::new();
    put(&mut values, "suit_to_body_mass_ratio", suit / body);
    if raw.get("worn").is_some_and(|w| !w.is_null()) {
        for item in list(raw, "worn", MAX_WORN)? {
            let id = text(item, "segment")?;
            let segment = SEGMENTS
                .iter()
                .find(|s| s.id == id)
                .ok_or(EngError::UnknownItem("segment"))?;
            let worn = number(item, "mass_kg", (0.0, 1000.0))?;
            let own = body * segment.fraction;
            checks.push(check_max(
                "worn_to_segment_mass_ratio",
                worn / own,
                "ratio",
                segment_limit,
            ));
        }
    }
    for segment in &SEGMENTS {
        put(
            &mut values,
            &format!("segment_mass_{}_kg", segment.id),
            body * segment.fraction,
        );
    }
    Ok(finish(
        "body_load",
        checks,
        values,
        vec![
            "segment masses use the classic Dempster mass fractions of total body mass",
            "ratio limits are conservative design guidelines and can be changed, they are not a standard",
            "fatigue, balance and range of motion are not evaluated",
        ],
        application(raw)?,
    ))
}
