use std::f64::consts::PI;

use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, number, optional, text};
use crate::report::{Report, check_max, check_min, finish, put};

const MEGA: f64 = 1.0e6;
const GIGA: f64 = 1.0e9;

#[derive(Debug)]
pub struct Section {
    pub inertia: f64,
    pub extreme: f64,
    pub area: f64,
}

pub fn section(raw: &Value) -> EngResult<Section> {
    match text(raw, "section")? {
        "rect" => {
            let width = number(raw, "width_m", (0.0005, 5.0))?;
            let height = number(raw, "height_m", (0.0005, 5.0))?;
            Ok(Section {
                inertia: width * height.powi(3) / 12.0,
                extreme: height / 2.0,
                area: width * height,
            })
        }
        "round" => {
            let diameter = number(raw, "diameter_m", (0.0005, 5.0))?;
            Ok(Section {
                inertia: PI * diameter.powi(4) / 64.0,
                extreme: diameter / 2.0,
                area: PI * diameter * diameter / 4.0,
            })
        }
        "tube" => {
            let outer = number(raw, "diameter_m", (0.001, 5.0))?;
            let wall = number(raw, "wall_m", (0.0001, 2.5))?;
            let inner = outer - 2.0 * wall;
            if inner <= 0.0 {
                return Err(EngError::BadField("wall_m"));
            }
            Ok(Section {
                inertia: PI * (outer.powi(4) - inner.powi(4)) / 64.0,
                extreme: outer / 2.0,
                area: PI * (outer * outer - inner * inner) / 4.0,
            })
        }
        _ => Err(EngError::BadField("section")),
    }
}

pub fn beam(raw: &Value) -> EngResult<Report> {
    let part = section(raw)?;
    let length = number(raw, "length_m", (0.001, 50.0))?;
    let force = number(raw, "force_n", (0.0, 1.0e7))?;
    let yield_pa = number(raw, "yield_mpa", (1.0, 10_000.0))? * MEGA;
    let modulus = number(raw, "modulus_gpa", (0.1, 1000.0))? * GIGA;
    let density = optional(raw, "density_kg_m3", (10.0, 30_000.0), 0.0)?;
    let required = optional(raw, "safety_factor_required", (1.0, 20.0), 2.0)?;
    let ratio = optional(raw, "deflection_ratio", (10.0, 10_000.0), 200.0)?;
    let (moment, deflection) = match (text(raw, "support")?, text(raw, "load")?) {
        ("cantilever", "point") => (
            force * length,
            force * length.powi(3) / (3.0 * modulus * part.inertia),
        ),
        ("cantilever", "uniform") => (
            force * length / 2.0,
            force * length.powi(3) / (8.0 * modulus * part.inertia),
        ),
        ("simply_supported", "point") => (
            force * length / 4.0,
            force * length.powi(3) / (48.0 * modulus * part.inertia),
        ),
        ("simply_supported", "uniform") => (
            force * length / 8.0,
            5.0 * force * length.powi(3) / (384.0 * modulus * part.inertia),
        ),
        ("cantilever" | "simply_supported", _) => return Err(EngError::BadField("load")),
        _ => return Err(EngError::BadField("support")),
    };
    let stress = moment * part.extreme / part.inertia;
    let factor = if stress > 0.0 {
        yield_pa / stress
    } else {
        1.0e6
    };
    let checks = vec![
        check_min("safety_factor", factor, "ratio", required),
        check_max(
            "deflection_mm",
            deflection * 1000.0,
            "mm",
            length * 1000.0 / ratio,
        ),
    ];
    let mut values = Map::new();
    put(&mut values, "max_moment_nm", moment);
    put(&mut values, "max_stress_mpa", stress / MEGA);
    put(&mut values, "deflection_mm", deflection * 1000.0);
    put(&mut values, "section_area_mm2", part.area * MEGA);
    put(&mut values, "mass_kg", part.area * length * density);
    Ok(finish(
        "beam",
        checks,
        values,
        vec![
            "linear elastic isotropic material with the given yield strength and modulus",
            "static load, no fatigue, no buckling, no stress concentration at holes or welds",
            "load is either at the free end, at mid span, or spread over the whole length",
            "material properties must come from a cited source and be checked against the supplier datasheet",
        ],
        application(raw)?,
    ))
}

pub fn bolt_joint(raw: &Value) -> EngResult<Report> {
    let diameter = number(raw, "diameter_mm", (1.0, 100.0))?;
    let pitch = number(raw, "pitch_mm", (0.2, 10.0))?;
    let count = number(raw, "bolts", (1.0, 64.0))?.floor();
    let tension = optional(raw, "tension_n", (0.0, 1.0e8), 0.0)?;
    let shear = optional(raw, "shear_n", (0.0, 1.0e8), 0.0)?;
    let yield_mpa = number(raw, "yield_mpa", (50.0, 3000.0))?;
    let required = optional(raw, "safety_factor_required", (1.0, 20.0), 2.0)?;
    let effective = diameter - 0.9382 * pitch;
    if effective <= 0.0 {
        return Err(EngError::BadField("pitch_mm"));
    }
    let stress_area = PI / 4.0 * effective * effective;
    let axial = tension / (count * stress_area);
    let tangential = shear / (count * stress_area);
    let equivalent = axial.hypot(tangential * 3.0_f64.sqrt());
    let factor = if equivalent > 0.0 {
        yield_mpa / equivalent
    } else {
        1.0e6
    };
    let checks = vec![check_min("bolt_safety_factor", factor, "ratio", required)];
    let mut values = Map::new();
    put(&mut values, "stress_area_mm2", stress_area);
    put(&mut values, "axial_stress_mpa", axial);
    put(&mut values, "shear_stress_mpa", tangential);
    put(&mut values, "equivalent_stress_mpa", equivalent);
    Ok(finish(
        "bolt_joint",
        checks,
        values,
        vec![
            "load shared equally by all bolts, which is optimistic for stiff or uneven plates",
            "shear taken through the threaded section and combined with tension by the von Mises criterion",
            "preload, joint stiffness, fatigue, thread stripping and plate bearing are not checked",
            "bolt yield strength must come from the stated property class or a cited datasheet",
        ],
        application(raw)?,
    ))
}

pub fn weld_fillet(raw: &Value) -> EngResult<Report> {
    let leg = number(raw, "leg_mm", (1.0, 50.0))?;
    let length = number(raw, "length_mm", (3.0, 5000.0))?;
    let force = number(raw, "force_n", (0.0, 1.0e8))?;
    let strength = number(raw, "filler_uts_mpa", (100.0, 2000.0))?;
    let required = optional(raw, "safety_factor_required", (1.0, 20.0), 3.0)?;
    let throat = leg * std::f64::consts::FRAC_1_SQRT_2;
    let stress = force / (throat * length);
    let allowable = 0.3 * strength;
    let factor = if stress > 0.0 {
        allowable / stress * required
    } else {
        1.0e6
    };
    let checks = vec![
        check_max("weld_shear_mpa", stress, "MPa", allowable / required),
        check_min("min_length_mm", length, "mm", 4.0 * leg),
    ];
    let mut values = Map::new();
    put(&mut values, "throat_mm", throat);
    put(&mut values, "shear_stress_mpa", stress);
    put(&mut values, "allowable_mpa", allowable);
    put(
        &mut values,
        "capacity_n",
        allowable / required * throat * length,
    );
    put(&mut values, "margin_ratio", factor / required);
    Ok(finish(
        "weld_fillet",
        checks,
        values,
        vec![
            "single straight fillet weld loaded in shear along its throat, load spread evenly along the length",
            "allowable shear taken as 30 percent of the filler tensile strength, divided by the safety factor",
            "no fatigue, no eccentric load, no heat affected zone weakening of the base metal",
            "filler strength must come from a cited datasheet and the weld must be made and inspected by a qualified welder",
        ],
        application(raw)?,
    ))
}
