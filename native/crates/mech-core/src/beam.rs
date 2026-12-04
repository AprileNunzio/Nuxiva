use serde_json::Value;

use crate::data::{DEFAULT_DEFLECTION_RATIO, DEFAULT_SAFETY_TARGET, material};
use crate::error::{MechError, MechResult};
use crate::report::{Report, check_max, check_min, finish};
use crate::request::{application, length, load, optional, text};
use crate::section::{self, Section};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Support {
    Cantilever,
    SimplySupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pattern {
    Point,
    Uniform,
}

fn moment(support: Support, pattern: Pattern, total: f64, span: f64) -> f64 {
    match (support, pattern) {
        (Support::Cantilever, Pattern::Point) => total * span,
        (Support::Cantilever, Pattern::Uniform) => total * span / 2.0,
        (Support::SimplySupported, Pattern::Point) => total * span / 4.0,
        (Support::SimplySupported, Pattern::Uniform) => total * span / 8.0,
    }
}

fn deflection(support: Support, pattern: Pattern, total: f64, span: f64, stiffness: f64) -> f64 {
    let base = total * span.powi(3) / stiffness;
    match (support, pattern) {
        (Support::Cantilever, Pattern::Point) => base / 3.0,
        (Support::Cantilever, Pattern::Uniform) => base / 8.0,
        (Support::SimplySupported, Pattern::Point) => base / 48.0,
        (Support::SimplySupported, Pattern::Uniform) => base * 5.0 / 384.0,
    }
}

fn setup(raw: &Value) -> MechResult<(Support, Pattern, f64, f64)> {
    let support = match text(raw, "support")? {
        "cantilever" => Support::Cantilever,
        "simply_supported" => Support::SimplySupported,
        _ => return Err(MechError::BadField("support")),
    };
    let span = length(raw, "length_mm")?;
    let spec = raw.get("load").ok_or(MechError::BadField("load"))?;
    let (pattern, total) = match text(spec, "type")? {
        "point" => (Pattern::Point, load(spec, "value_n")?),
        "uniform" => (Pattern::Uniform, load(spec, "value_n_per_mm")? * span),
        _ => return Err(MechError::BadField("load")),
    };
    Ok((support, pattern, span, total))
}

fn stress(section: Section, moment_nmm: f64) -> f64 {
    moment_nmm * section.extreme / section.inertia
}

pub fn evaluate(raw: &Value) -> MechResult<Report> {
    let mat = material(text(raw, "material")?).ok_or(MechError::UnknownMaterial)?;
    let section = section::parse(raw.get("section").ok_or(MechError::BadField("section"))?)?;
    let (support, pattern, span, total) = setup(raw)?;
    let target = optional(raw, "safety_target", (1.0, 20.0), DEFAULT_SAFETY_TARGET)?;
    let ratio = optional(
        raw,
        "deflection_ratio",
        (50.0, 2000.0),
        DEFAULT_DEFLECTION_RATIO,
    )?;
    let sigma = stress(section, moment(support, pattern, total, span));
    let delta = deflection(
        support,
        pattern,
        total,
        span,
        mat.young_mpa * section.inertia,
    );
    let factor = if sigma > 0.0 {
        mat.yield_mpa / sigma
    } else {
        1.0e6
    };
    let checks = vec![
        check_max("bending_stress", sigma, "MPa", mat.yield_mpa),
        check_min("safety_factor", factor, "-", target),
        check_max("deflection", delta, "mm", span / ratio),
    ];
    let assumptions = vec![
        "assume_linear_elastic",
        "assume_static_load",
        "assume_prismatic_section",
        "assume_self_weight_ignored",
        "assume_no_stress_concentration",
        "assume_bending_about_strong_axis",
    ];
    Ok(finish("beam", checks, assumptions, application(raw)?))
}
