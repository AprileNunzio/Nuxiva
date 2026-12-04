use serde_json::{Map, Value};

use crate::error::EngResult;
use crate::input::{application, maybe, number, optional};
use crate::report::{Report, check_max, finish, put};

const GRAVITY: f64 = 9.806_65;

pub fn evaluate(raw: &Value) -> EngResult<Report> {
    let mass = number(raw, "mass_kg", (0.01, 5000.0))?;
    let lever = number(raw, "lever_m", (0.01, 20.0))?;
    let angle = optional(raw, "angle_deg", (0.0, 90.0), 90.0)?.to_radians();
    let accel = optional(raw, "accel_rad_s2", (0.0, 10_000.0), 5.0)?;
    let extra_inertia = optional(raw, "extra_inertia_kg_m2", (0.0, 100_000.0), 0.0)?;
    let ratio = optional(raw, "gear_ratio", (1.0, 100_000.0), 1.0)?;
    let gear_eff = optional(raw, "gear_efficiency", (0.2, 1.0), 0.8)?;
    let motor_eff = optional(raw, "motor_efficiency", (0.2, 0.98), 0.8)?;
    let kt = number(raw, "kt_nm_per_a", (0.0001, 1000.0))?;
    let rated_current = number(raw, "rated_current_a", (0.01, 10_000.0))?;
    let speed = optional(raw, "joint_speed_deg_s", (0.0, 100_000.0), 0.0)?;
    let torque =
        mass * GRAVITY * lever * angle.sin() + (mass * lever * lever + extra_inertia) * accel;
    let motor_torque = torque / (ratio * gear_eff);
    let current = motor_torque / kt;
    let joint_w = speed.to_radians() * torque;
    let motor_rpm = speed * ratio / 6.0;
    let mut checks = vec![check_max("motor_current_a", current, "A", rated_current)];
    if let Some(limit) = maybe(raw, "no_load_rpm", (1.0, 1.0e6))? {
        checks.push(check_max("motor_rpm", motor_rpm, "rpm", limit * 0.8));
    }
    let mut values = Map::new();
    put(&mut values, "joint_torque_nm", torque);
    put(&mut values, "motor_torque_nm", motor_torque);
    put(&mut values, "motor_current_a", current);
    put(&mut values, "motor_rpm", motor_rpm);
    put(&mut values, "mechanical_power_w", joint_w);
    put(
        &mut values,
        "electrical_power_w",
        joint_w / (gear_eff * motor_eff),
    );
    put(&mut values, "continuous_torque_nm", kt * rated_current);
    Ok(finish(
        "joint_drive",
        checks,
        values,
        vec![
            "load treated as a point mass at the lever arm",
            "torque is static weight at the given angle from vertical plus inertia at the given acceleration",
            "motor torque constant is linear, friction and cogging are folded into the efficiencies",
            "motor speed must stay below 80 percent of the no load speed",
        ],
        application(raw)?,
    ))
}
