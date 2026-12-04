use std::f64::consts::PI;

use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, maybe, number, optional, text};
use crate::report::{Report, check_max, check_min, finish, put};

struct Fluid {
    id: &'static str,
    density: f64,
    viscosity: f64,
}

const FLUIDS: [Fluid; 3] = [
    Fluid {
        id: "hydraulic_oil_iso32",
        density: 870.0,
        viscosity: 32.0e-6,
    },
    Fluid {
        id: "hydraulic_oil_iso46",
        density: 875.0,
        viscosity: 46.0e-6,
    },
    Fluid {
        id: "water",
        density: 998.0,
        viscosity: 1.0e-6,
    },
];
const ROUGHNESS_M: f64 = 1.5e-6;
const BAR: f64 = 1.0e5;

fn fluid(raw: &Value) -> EngResult<&'static Fluid> {
    let id = if raw.get("fluid").is_none_or(Value::is_null) {
        "hydraulic_oil_iso32"
    } else {
        text(raw, "fluid")?
    };
    FLUIDS
        .iter()
        .find(|f| f.id == id)
        .ok_or(EngError::UnknownItem("fluid"))
}

fn area_mm2(diameter: f64) -> f64 {
    PI / 4.0 * diameter * diameter
}

pub fn cylinder(raw: &Value) -> EngResult<Report> {
    let bore = number(raw, "bore_mm", (4.0, 1000.0))?;
    let rod = number(raw, "rod_mm", (0.0, 999.0))?;
    if rod >= bore {
        return Err(EngError::BadField("rod_mm"));
    }
    let pressure = number(raw, "pressure_bar", (0.5, 700.0))?;
    let flow = number(raw, "flow_lpm", (0.001, 5000.0))?;
    let factor = optional(raw, "safety_factor", (1.0, 20.0), 1.25)?;
    let (a_push, a_pull) = (area_mm2(bore), area_mm2(bore) - area_mm2(rod));
    let (push, pull) = (
        pressure * BAR * a_push * 1.0e-6,
        pressure * BAR * a_pull * 1.0e-6,
    );
    let flow_mm3_s = flow * 1.0e6 / 60.0;
    let mut checks = Vec::new();
    if let Some(load) = maybe(raw, "load_n", (0.0, 1.0e8))? {
        checks.push(check_min("extend_force_n", push, "N", load * factor));
        checks.push(check_min("retract_force_n", pull, "N", load * factor));
    }
    if let Some(speed) = maybe(raw, "min_speed_mm_s", (0.001, 100_000.0))? {
        checks.push(check_min(
            "extend_speed_mm_s",
            flow_mm3_s / a_push,
            "mm/s",
            speed,
        ));
    }
    let mut values = Map::new();
    put(&mut values, "extend_force_n", push);
    put(&mut values, "retract_force_n", pull);
    put(&mut values, "extend_speed_mm_s", flow_mm3_s / a_push);
    put(&mut values, "retract_speed_mm_s", flow_mm3_s / a_pull);
    put(
        &mut values,
        "extend_volume_ml_per_100mm",
        a_push * 100.0 / 1000.0,
    );
    if checks.is_empty() {
        checks.push(check_max("pressure_bar", pressure, "bar", 700.0));
    }
    Ok(finish(
        "hydraulic_cylinder",
        checks,
        values,
        vec![
            "ideal cylinder without seal friction or back pressure",
            "rod buckling and mounting loads are not checked",
        ],
        application(raw)?,
    ))
}

pub fn line(raw: &Value) -> EngResult<Report> {
    let fluid = fluid(raw)?;
    let flow = number(raw, "flow_lpm", (0.001, 5000.0))? / 60_000.0;
    let diameter = number(raw, "id_mm", (1.0, 500.0))? * 1.0e-3;
    let length = number(raw, "length_m", (0.01, 1000.0))?;
    let (kind, limit_speed) = match raw.get("line_type").and_then(Value::as_str) {
        None | Some("pressure") => ("pressure", 5.0),
        Some("return") => ("return", 3.0),
        Some("suction") => ("suction", 1.2),
        Some(_) => return Err(EngError::BadField("line_type")),
    };
    let max_drop = optional(raw, "max_drop_bar", (0.01, 700.0), 3.0)?;
    let speed = flow / (PI / 4.0 * diameter * diameter);
    let reynolds = speed * diameter / fluid.viscosity;
    let friction = if reynolds < 2300.0 {
        64.0 / reynolds.max(f64::EPSILON)
    } else {
        0.25 / ((ROUGHNESS_M / (3.7 * diameter) + 5.74 / reynolds.powf(0.9)).log10()).powi(2)
    };
    let drop = friction * length / diameter * fluid.density * speed * speed / 2.0 / BAR;
    let mut values = Map::new();
    put(&mut values, "velocity_m_s", speed);
    put(&mut values, "reynolds", reynolds);
    put(&mut values, "friction_factor", friction);
    put(&mut values, "pressure_drop_bar", drop);
    put(
        &mut values,
        "flow_regime_turbulent",
        f64::from(u8::from(reynolds >= 2300.0)),
    );
    let _ = kind;
    Ok(finish(
        "hydraulic_line",
        vec![
            check_max("velocity_m_s", speed, "m/s", limit_speed),
            check_max("pressure_drop_bar", drop, "bar", max_drop),
        ],
        values,
        vec![
            "straight smooth tube, fittings and bends add loss",
            "laminar below Reynolds 2300, Swamee-Jain above",
        ],
        application(raw)?,
    ))
}

pub fn pump(raw: &Value) -> EngResult<Report> {
    let flow = number(raw, "flow_lpm", (0.001, 5000.0))? / 60_000.0;
    let pressure = number(raw, "pressure_bar", (0.5, 700.0))? * BAR;
    let pump_eff = optional(raw, "pump_efficiency", (0.3, 0.97), 0.8)?;
    let motor_eff = optional(raw, "motor_efficiency", (0.3, 0.98), 0.85)?;
    let hydraulic = flow * pressure;
    let electrical = hydraulic / (pump_eff * motor_eff);
    let mut values = Map::new();
    put(&mut values, "hydraulic_power_w", hydraulic);
    put(&mut values, "shaft_power_w", hydraulic / pump_eff);
    put(&mut values, "electrical_power_w", electrical);
    let mut checks = Vec::new();
    if let Some(volts) = maybe(raw, "supply_voltage_v", (1.0, 1000.0))? {
        let amps = electrical / volts;
        put(&mut values, "supply_current_a", amps);
        if let Some(limit) = maybe(raw, "max_supply_current_a", (0.01, 100_000.0))? {
            checks.push(check_max("supply_current_a", amps, "A", limit));
        }
    }
    if checks.is_empty() {
        checks.push(check_max("electrical_power_w", electrical, "W", 1.0e7));
    }
    Ok(finish(
        "hydraulic_pump",
        checks,
        values,
        vec!["steady operating point, no start-up peak"],
        application(raw)?,
    ))
}
