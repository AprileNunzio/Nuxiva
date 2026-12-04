use std::collections::VecDeque;

use serde_json::{Map, Value};

use crate::error::EngResult;
use crate::input::{application, number, optional};
use crate::report::{Report, check_max, check_min, finish, put};

const STEPS_MAX: usize = 400_000;

pub fn pid_loop(raw: &Value) -> EngResult<Report> {
    let gain = number(raw, "plant_gain", (0.0001, 1.0e6))?;
    let tau = number(raw, "plant_tau_s", (0.0001, 1.0e4))?;
    let delay = optional(raw, "delay_s", (0.0, 100.0), 0.0)?;
    let kp = number(raw, "kp", (0.0, 1.0e6))?;
    let ki = optional(raw, "ki", (0.0, 1.0e6), 0.0)?;
    let kd = optional(raw, "kd", (0.0, 1.0e6), 0.0)?;
    let step = optional(raw, "dt_s", (1.0e-5, 1.0), tau / 200.0)?;
    let horizon = optional(raw, "horizon_s", (0.01, 1.0e4), tau * 20.0)?;
    let limit = optional(raw, "output_limit", (1.0e-6, 1.0e9), 1.0e9)?;
    let max_overshoot = optional(raw, "max_overshoot_pct", (0.0, 500.0), 20.0)?;
    let max_settle = optional(raw, "max_settling_s", (0.001, 1.0e4), horizon / 2.0)?;
    let count = (horizon / step).ceil();
    if count > STEPS_MAX as f64 {
        return Err(crate::error::EngError::BadField("horizon_s"));
    }
    let count = count as usize;
    let lag = (delay / step).round() as usize;
    if lag > STEPS_MAX {
        return Err(crate::error::EngError::BadField("delay_s"));
    }
    let mut queue: VecDeque<f64> = std::iter::repeat_n(0.0, lag).collect();
    let (mut state, mut integral, mut previous) = (0.0_f64, 0.0_f64, 1.0_f64);
    let (mut peak, mut settled_at, mut diverged) = (0.0_f64, 0.0_f64, false);
    let mut saturated = false;
    for index in 1..=count {
        let error = 1.0 - state;
        let derivative = (error - previous) / step;
        previous = error;
        let unlimited = kp * error + ki * integral + kd * derivative;
        let output = unlimited.clamp(-limit, limit);
        if (output - unlimited).abs() > f64::EPSILON {
            saturated = true;
        } else {
            integral += error * step;
        }
        queue.push_back(output);
        let applied = queue.pop_front().unwrap_or(0.0);
        state += step * (gain * applied - state) / tau;
        if !state.is_finite() || state.abs() > 1.0e6 {
            diverged = true;
            break;
        }
        peak = peak.max(state);
        if (state - 1.0).abs() > 0.02 {
            settled_at = index as f64 * step;
        }
    }
    let final_error = if diverged {
        f64::INFINITY
    } else {
        (1.0 - state).abs()
    };
    let overshoot = if diverged {
        1.0e6
    } else {
        ((peak - 1.0) * 100.0).max(0.0)
    };
    let settling = if diverged { horizon } else { settled_at };
    let checks = vec![
        check_max("overshoot_pct", overshoot, "%", max_overshoot),
        check_max("settling_s", settling, "s", max_settle),
        check_max("final_error_pct", final_error * 100.0, "%", 2.0),
    ];
    let mut values = Map::new();
    put(&mut values, "overshoot_pct", overshoot.min(1.0e6));
    put(&mut values, "settling_s", settling);
    put(
        &mut values,
        "final_error_pct",
        (final_error * 100.0).min(1.0e6),
    );
    put(&mut values, "diverged", f64::from(u8::from(diverged)));
    put(
        &mut values,
        "output_saturated",
        f64::from(u8::from(saturated)),
    );
    Ok(finish(
        "pid_loop",
        checks,
        values,
        vec![
            "plant is a first order lag with a pure delay, simulated with a fixed step for a unit step setpoint",
            "real actuators, sensor noise, backlash and changing load are not modelled",
            "settling is the last time the output is more than 2 percent from the setpoint",
            "tune again on the real system and keep a hardware emergency stop independent of this loop",
        ],
        application(raw)?,
    ))
}

pub fn sensor_chain(raw: &Value) -> EngResult<Report> {
    let span = number(raw, "span", (1.0e-9, 1.0e12))?;
    let resolution = number(raw, "resolution_needed", (1.0e-12, 1.0e12))?;
    let bits = number(raw, "adc_bits", (1.0, 32.0))?.floor();
    let rate = number(raw, "sample_rate_hz", (0.001, 1.0e9))?;
    let bandwidth = number(raw, "signal_bandwidth_hz", (0.0, 1.0e9))?;
    let noise = optional(raw, "noise_rms", (0.0, 1.0e12), 0.0)?;
    let lsb = span / 2.0_f64.powf(bits);
    let enob_loss = if noise > lsb {
        (noise / lsb).log2()
    } else {
        0.0
    };
    let effective = (bits - enob_loss).max(0.0);
    let effective_lsb = span / 2.0_f64.powf(effective);
    let checks = vec![
        check_max("resolution", effective_lsb, "units", resolution),
        check_min("sample_rate_hz", rate, "Hz", bandwidth * 2.0),
    ];
    let mut values = Map::new();
    put(&mut values, "lsb", lsb);
    put(&mut values, "effective_bits", effective);
    put(&mut values, "effective_lsb", effective_lsb);
    put(&mut values, "nyquist_hz", rate / 2.0);
    Ok(finish(
        "sensor_chain",
        checks,
        values,
        vec![
            "noise larger than one step removes log2 of the ratio from the effective bits",
            "sample rate must be at least twice the signal bandwidth, a real design wants a margin and an anti alias filter",
            "sensor accuracy, drift and calibration are not included",
        ],
        application(raw)?,
    ))
}
