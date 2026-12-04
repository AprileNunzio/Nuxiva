use std::f64::consts::PI;

use serde_json::{Map, Value};

use crate::error::EngResult;
use crate::input::{application, number, optional};
use crate::report::{Report, check_max, check_min, finish, put};
use crate::structure::section;

const MEGA: f64 = 1.0e6;
const GIGA: f64 = 1.0e9;

pub fn column(raw: &Value) -> EngResult<Report> {
    let part = section(raw)?;
    let length = number(raw, "length_m", (0.05, 100.0))?;
    let factor = optional(raw, "effective_length_factor", (0.5, 2.5), 1.0)?;
    let axial = number(raw, "axial_n", (0.0, 1.0e9))?;
    let modulus = number(raw, "modulus_gpa", (0.1, 1000.0))? * GIGA;
    let yield_pa = number(raw, "yield_mpa", (1.0, 10_000.0))? * MEGA;
    let required = optional(raw, "safety_factor_required", (1.0, 20.0), 3.0)?;
    let effective = factor * length;
    let critical = PI * PI * modulus * part.inertia / (effective * effective);
    let radius = (part.inertia / part.area).sqrt();
    let slenderness = effective / radius;
    let transition = (2.0 * PI * PI * modulus / yield_pa).sqrt();
    let crushing = yield_pa * part.area;
    let capacity = critical.min(crushing);
    let ratio = if axial > 0.0 { capacity / axial } else { 1.0e6 };
    let mut values = Map::new();
    put(&mut values, "euler_critical_n", critical);
    put(&mut values, "crushing_n", crushing);
    put(&mut values, "slenderness", slenderness);
    put(&mut values, "transition_slenderness", transition);
    put(
        &mut values,
        "euler_valid",
        f64::from(u8::from(slenderness >= transition)),
    );
    Ok(finish(
        "column_buckling",
        vec![check_min(
            "buckling_safety_factor",
            ratio,
            "ratio",
            required,
        )],
        values,
        vec![
            "perfectly straight column with a centred axial load and an effective length factor given by the end supports",
            "capacity is the smaller of the Euler load and the crushing load, which is conservative for stocky columns",
            "no eccentricity, imperfections, residual stress, lateral load, fire or seismic action",
            "buildings and bridges need a structural engineer who applies the local code",
        ],
        application(raw)?,
    ))
}

pub fn footing(raw: &Value) -> EngResult<Report> {
    let axial = number(raw, "axial_n", (0.0, 1.0e10))?;
    let width = number(raw, "width_m", (0.1, 100.0))?;
    let length = number(raw, "length_m", (0.1, 100.0))?;
    let allowable = number(raw, "allowable_kpa", (1.0, 10_000.0))?;
    let horizontal = optional(raw, "horizontal_n", (0.0, 1.0e10), 0.0)?;
    let friction = optional(raw, "friction_coefficient", (0.05, 1.0), 0.5)?;
    let pressure = axial / (width * length) / 1000.0;
    let sliding = if horizontal > 0.0 {
        friction * axial / horizontal
    } else {
        1.0e6
    };
    let mut values = Map::new();
    put(&mut values, "bearing_pressure_kpa", pressure);
    put(&mut values, "sliding_safety_factor", sliding);
    Ok(finish(
        "footing",
        vec![
            check_max("bearing_pressure_kpa", pressure, "kPa", allowable),
            check_min("sliding_safety_factor", sliding, "ratio", 1.5),
        ],
        values,
        vec![
            "uniform pressure under a rectangular footing with a centred vertical load, self weight included in the load by the caller",
            "allowable bearing pressure must come from a geotechnical report for the real site",
            "settlement, groundwater, frost, overturning and eccentric loads are not checked",
            "foundations of buildings need a geotechnical survey and a qualified engineer",
        ],
        application(raw)?,
    ))
}
