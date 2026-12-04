use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, list, maybe, number, optional};
use crate::report::{Report, check_max, check_min, finish, put};

pub fn pv_system(raw: &Value) -> EngResult<Report> {
    let daily = number(raw, "daily_kwh", (0.001, 100_000.0))?;
    let sun = number(raw, "peak_sun_hours", (0.5, 9.0))?;
    let loss = optional(raw, "system_losses", (0.0, 0.6), 0.25)?;
    let panel_wp = number(raw, "panel_wp", (10.0, 1500.0))?;
    let autonomy = optional(raw, "autonomy_days", (0.0, 14.0), 1.0)?;
    let depth = optional(raw, "depth_of_discharge", (0.2, 0.95), 0.8)?;
    let volts = optional(raw, "battery_voltage_v", (3.0, 1000.0), 48.0)?;
    let peak = number(raw, "peak_load_w", (1.0, 1.0e8))?;
    let margin = optional(raw, "inverter_margin", (1.0, 3.0), 1.25)?;
    let max_panels = maybe(raw, "max_panels", (1.0, 100_000.0))?;
    let array_w = daily * 1000.0 / (sun * (1.0 - loss));
    let panels = (array_w / panel_wp).ceil();
    let battery_kwh = daily * autonomy / depth;
    let mut values = Map::new();
    put(&mut values, "array_kwp", array_w / 1000.0);
    put(&mut values, "panels", panels);
    put(&mut values, "battery_kwh_nominal", battery_kwh);
    put(&mut values, "battery_ah", battery_kwh * 1000.0 / volts);
    put(&mut values, "inverter_w", peak * margin);
    Ok(finish(
        "pv_system",
        vec![check_max(
            "panels",
            panels,
            "n",
            max_panels.unwrap_or(panels),
        )],
        values,
        vec![
            "daily energy balanced against the average peak sun hours of the worst month supplied by the caller",
            "system losses cover wiring, inverter, temperature and dirt as one factor",
            "battery sized for the stated days of autonomy at the allowed depth of discharge, ageing not included",
            "peak sun hours must come from a cited irradiance source for the real site and orientation",
        ],
        application(raw)?,
    ))
}

pub fn heat_load(raw: &Value) -> EngResult<Report> {
    let delta = number(raw, "delta_t_k", (1.0, 80.0))?;
    let volume = number(raw, "volume_m3", (1.0, 1.0e7))?;
    let changes = optional(raw, "air_changes_per_h", (0.0, 20.0), 0.5)?;
    let margin = optional(raw, "safety_margin", (1.0, 2.0), 1.15)?;
    let installed = maybe(raw, "installed_power_w", (1.0, 1.0e9))?;
    let mut fabric = 0.0_f64;
    for surface in list(raw, "surfaces", 128)? {
        let area = number(surface, "area_m2", (0.01, 1.0e6))?;
        let u = number(surface, "u_w_m2k", (0.05, 12.0))?;
        fabric += area * u * delta;
    }
    if fabric <= 0.0 {
        return Err(EngError::BadField("surfaces"));
    }
    let ventilation = 0.34 * changes * volume * delta;
    let required = (fabric + ventilation) * margin;
    let mut values = Map::new();
    put(&mut values, "fabric_loss_w", fabric);
    put(&mut values, "ventilation_loss_w", ventilation);
    put(&mut values, "required_power_w", required);
    let check = match installed {
        Some(power) => check_min("installed_power_w", power, "W", required),
        None => check_min("required_power_w", required, "W", required),
    };
    Ok(finish(
        "heat_load",
        vec![check],
        values,
        vec![
            "steady state heat loss through each surface as U times area times the temperature difference",
            "ventilation loss uses 0.34 Wh per cubic metre and kelvin for the stated air changes per hour",
            "solar and internal gains, thermal bridges, humidity and cooling latent load are not included",
            "U values must come from the actual construction or a cited datasheet, not from a guess",
        ],
        application(raw)?,
    ))
}
