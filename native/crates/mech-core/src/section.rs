use serde_json::Value;

use crate::data::LENGTH_MM;
use crate::error::{MechError, MechResult};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub area: f64,
    pub inertia: f64,
    pub extreme: f64,
}

fn dim(map: &Value, key: &'static str) -> MechResult<f64> {
    let value = map
        .get(key)
        .and_then(Value::as_f64)
        .ok_or(MechError::BadField(key))?;
    if value.is_finite() && value >= LENGTH_MM.0 && value <= LENGTH_MM.1 {
        Ok(value)
    } else {
        Err(MechError::BadField(key))
    }
}

pub fn parse(raw: &Value) -> MechResult<Section> {
    let kind = raw
        .get("shape")
        .and_then(Value::as_str)
        .ok_or(MechError::BadField("shape"))?;
    match kind {
        "rectangle" => Ok(rectangle(dim(raw, "width_mm")?, dim(raw, "height_mm")?)),
        "circle" => Ok(circle(dim(raw, "diameter_mm")?)),
        "hollow_rectangle" => hollow_rectangle(
            dim(raw, "width_mm")?,
            dim(raw, "height_mm")?,
            dim(raw, "wall_mm")?,
        ),
        "hollow_circle" => hollow_circle(dim(raw, "diameter_mm")?, dim(raw, "wall_mm")?),
        _ => Err(MechError::BadField("shape")),
    }
}

fn rectangle(b: f64, h: f64) -> Section {
    Section {
        area: b * h,
        inertia: b * h.powi(3) / 12.0,
        extreme: h / 2.0,
    }
}

fn circle(d: f64) -> Section {
    Section {
        area: std::f64::consts::PI * d * d / 4.0,
        inertia: std::f64::consts::PI * d.powi(4) / 64.0,
        extreme: d / 2.0,
    }
}

fn hollow_rectangle(b: f64, h: f64, t: f64) -> MechResult<Section> {
    if t * 2.0 >= b.min(h) {
        return Err(MechError::BadField("wall_mm"));
    }
    let (bi, hi) = (b - 2.0 * t, h - 2.0 * t);
    Ok(Section {
        area: b * h - bi * hi,
        inertia: (b * h.powi(3) - bi * hi.powi(3)) / 12.0,
        extreme: h / 2.0,
    })
}

fn hollow_circle(d: f64, t: f64) -> MechResult<Section> {
    if t * 2.0 >= d {
        return Err(MechError::BadField("wall_mm"));
    }
    let di = d - 2.0 * t;
    let pi = std::f64::consts::PI;
    Ok(Section {
        area: pi * (d * d - di * di) / 4.0,
        inertia: pi * (d.powi(4) - di.powi(4)) / 64.0,
        extreme: d / 2.0,
    })
}
