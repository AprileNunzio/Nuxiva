use serde_json::Value;

use crate::data::{DEFAULT_SAFETY_TARGET, PARTIAL_BOLT, TENSION_FACTOR, bolt_class, stress_area};
use crate::error::{MechError, MechResult};
use crate::report::{Report, check_max, finish};
use crate::request::{application, count, load, optional, text};

const INTERACTION_TENSION: f64 = 1.4;

pub fn evaluate(raw: &Value) -> MechResult<Report> {
    let area = stress_area(text(raw, "size")?).ok_or(MechError::UnknownFastener)?;
    let class = bolt_class(text(raw, "class")?).ok_or(MechError::UnknownFastener)?;
    let bolts = count(raw, "count")?;
    let planes = optional(raw, "shear_planes", (1.0, 2.0), 1.0)?.round();
    let factor = optional(raw, "safety_target", (1.0, 20.0), DEFAULT_SAFETY_TARGET)?;
    let shear = load(raw, "shear_n")? * factor / bolts;
    let tension = load(raw, "tension_n")? * factor / bolts;
    let shear_cap = class.shear_factor * class.ultimate_mpa * area * planes / PARTIAL_BOLT;
    let tension_cap = TENSION_FACTOR * class.ultimate_mpa * area / PARTIAL_BOLT;
    let interaction = shear / shear_cap + tension / (INTERACTION_TENSION * tension_cap);
    let checks = vec![
        check_max("bolt_shear", shear, "N", shear_cap),
        check_max("bolt_tension", tension, "N", tension_cap),
        check_max("bolt_interaction", interaction, "-", 1.0),
    ];
    let assumptions = vec![
        "assume_static_load",
        "assume_load_shared_equally",
        "assume_resistance_includes_partial_factor",
        "assume_threads_outside_shear_plane_not_considered",
        "assume_no_prying",
    ];
    Ok(finish("bolt_group", checks, assumptions, application(raw)?))
}
