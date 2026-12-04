use std::f64::consts::PI;

use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, maybe, number, optional};
use crate::report::{Report, check_max, check_min, finish, put};

pub fn rc_filter(raw: &Value) -> EngResult<Report> {
    let resistance = number(raw, "r_ohm", (0.001, 1.0e12))?;
    let capacitance = number(raw, "c_f", (1.0e-15, 10.0))?;
    let target = maybe(raw, "target_hz", (0.001, 1.0e12))?;
    let corner = 1.0 / (2.0 * PI * resistance * capacitance);
    let mut values = Map::new();
    put(&mut values, "corner_hz", corner);
    put(&mut values, "time_constant_s", resistance * capacitance);
    let error = target.map_or(0.0, |t| (corner / t - 1.0).abs() * 100.0);
    Ok(finish(
        "rc_filter",
        vec![check_max("corner_error_pct", error, "%", 10.0)],
        values,
        vec![
            "first order passive filter with no load and ideal parts",
            "capacitor tolerance, temperature drift and source impedance move the corner frequency",
        ],
        application(raw)?,
    ))
}

pub fn led_resistor(raw: &Value) -> EngResult<Report> {
    let supply = number(raw, "supply_v", (0.5, 1000.0))?;
    let drop = number(raw, "led_v", (0.5, 100.0))?;
    let milliamps = number(raw, "led_ma", (0.1, 5000.0))?;
    let max_ma = optional(raw, "led_max_ma", (0.1, 5000.0), milliamps)?;
    if supply <= drop {
        return Err(EngError::BadField("supply_v"));
    }
    let amps = milliamps / 1000.0;
    let resistance = (supply - drop) / amps;
    let mut values = Map::new();
    put(&mut values, "resistor_ohm", resistance);
    put(&mut values, "resistor_power_w", (supply - drop) * amps);
    put(
        &mut values,
        "recommended_power_w",
        (supply - drop) * amps * 2.0,
    );
    Ok(finish(
        "led_resistor",
        vec![check_max("led_ma", milliamps, "mA", max_ma)],
        values,
        vec![
            "constant forward voltage at the working current",
            "pick the next standard resistor value up and a power rating of at least twice the dissipation",
        ],
        application(raw)?,
    ))
}

pub fn divider(raw: &Value) -> EngResult<Report> {
    let vin = number(raw, "vin_v", (0.01, 10_000.0))?;
    let top = number(raw, "r1_ohm", (0.1, 1.0e12))?;
    let bottom = number(raw, "r2_ohm", (0.1, 1.0e12))?;
    let load = maybe(raw, "load_ohm", (0.1, 1.0e12))?;
    let target = maybe(raw, "target_v", (0.0, 10_000.0))?;
    let lower = load.map_or(bottom, |l| bottom * l / (bottom + l));
    let vout = vin * lower / (top + lower);
    let mut values = Map::new();
    put(&mut values, "vout_v", vout);
    put(&mut values, "current_ma", vin / (top + lower) * 1000.0);
    let error = target.map_or(0.0, |t| {
        if t > 0.0 {
            (vout / t - 1.0).abs() * 100.0
        } else {
            0.0
        }
    });
    Ok(finish(
        "divider",
        vec![
            check_max("output_error_pct", error, "%", 5.0),
            check_min("vout_v", vout, "V", 0.0),
        ],
        values,
        vec![
            "resistive divider with an optional resistive load in parallel with the lower resistor",
            "resistor tolerance and the input impedance of the next stage change the real output",
        ],
        application(raw)?,
    ))
}
