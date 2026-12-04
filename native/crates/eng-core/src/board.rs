use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, maybe, number, optional, text};
use crate::report::{Report, check_max, check_min, finish, put};

const MIL_MM: f64 = 0.0254;
const OUNCE_MIL: f64 = 1.378;

pub fn trace_width(raw: &Value) -> EngResult<Report> {
    let current = number(raw, "current_a", (0.001, 100.0))?;
    let rise = optional(raw, "temp_rise_c", (1.0, 100.0), 10.0)?;
    let ounces = optional(raw, "copper_oz", (0.25, 6.0), 1.0)?;
    let constant = match raw.get("layer").and_then(Value::as_str) {
        None | Some("external") => 0.048,
        Some("internal") => 0.024,
        Some(_) => return Err(EngError::BadField("layer")),
    };
    let area_mil2 = (current / (constant * rise.powf(0.44))).powf(1.0 / 0.725);
    let width = area_mil2 / (ounces * OUNCE_MIL) * MIL_MM;
    let available = maybe(raw, "available_width_mm", (0.01, 100.0))?;
    let mut values = Map::new();
    put(&mut values, "min_width_mm", width);
    put(
        &mut values,
        "cross_section_mm2",
        area_mil2 * MIL_MM * MIL_MM,
    );
    Ok(finish(
        "trace_width",
        vec![check_max(
            "min_width_mm",
            width,
            "mm",
            available.unwrap_or(width),
        )],
        values,
        vec![
            "IPC-2221 curve fit for a straight trace in still air, valid up to about 35 A and 100 C rise",
            "neighbouring traces, planes, vias and enclosure heat change the real temperature",
            "voltage clearance, creepage and manufacturing limits are not checked",
        ],
        application(raw)?,
    ))
}

pub fn microstrip(raw: &Value) -> EngResult<Report> {
    let width = number(raw, "width_mm", (0.02, 50.0))?;
    let height = number(raw, "height_mm", (0.02, 20.0))?;
    let thickness = optional(raw, "thickness_mm", (0.0, 1.0), 0.035)?;
    let permittivity = number(raw, "er", (1.0, 20.0))?;
    let target = maybe(raw, "target_ohm", (5.0, 300.0))?;
    let ratio = width / height;
    if text(raw, "line")? != "microstrip" || !(0.1..=2.0).contains(&ratio) {
        return Err(EngError::BadField("width_mm"));
    }
    let z0 = 87.0 / (permittivity + 1.41).sqrt() * (5.98 * height / (0.8 * width + thickness)).ln();
    let error = target.map_or(0.0, |t| (z0 / t - 1.0).abs() * 100.0);
    let mut values = Map::new();
    put(&mut values, "impedance_ohm", z0);
    put(&mut values, "width_to_height", ratio);
    Ok(finish(
        "microstrip",
        vec![
            check_max("impedance_error_pct", error, "%", 10.0),
            check_min("impedance_ohm", z0, "ohm", 10.0),
        ],
        values,
        vec![
            "surface microstrip over a solid plane, closed form approximation valid for width to height from 0.1 to 2",
            "solder mask, frequency dependence and etch variation are not modelled",
            "high speed designs need the fabricator stack up and a field solver",
        ],
        application(raw)?,
    ))
}
