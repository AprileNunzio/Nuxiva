#![forbid(unsafe_code)]
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub mod board;
pub mod body;
pub mod chemistry;
pub mod civil;
pub mod control;
pub mod drive;
pub mod electronics;
pub mod energy;
pub mod error;
pub mod harness;
pub mod hydraulic;
pub mod input;
pub mod kicad;
pub mod logistics;
pub mod mcu;
pub mod planning;
pub mod power;
pub mod radio;
pub mod report;
pub mod structure;
pub mod thermal;
pub mod wire;

use serde_json::Value;

pub use error::{EngError, EngResult};

pub const MAX_INPUT: usize = 65_536;

pub fn evaluate(input: &str) -> EngResult<String> {
    if input.len() > MAX_INPUT {
        return Err(EngError::TooLarge);
    }
    let raw: Value = serde_json::from_str(input).map_err(|_| EngError::BadJson)?;
    let report = match raw.get("kind").and_then(Value::as_str) {
        Some("joint_drive") => drive::evaluate(&raw)?,
        Some("body_load") => body::evaluate(&raw)?,
        Some("wire") => wire::evaluate(&raw)?,
        Some("power_budget") => power::evaluate(&raw)?,
        Some("hydraulic_cylinder") => hydraulic::cylinder(&raw)?,
        Some("hydraulic_line") => hydraulic::line(&raw)?,
        Some("hydraulic_pump") => hydraulic::pump(&raw)?,
        Some("thermal") => thermal::evaluate(&raw)?,
        Some("beam") => structure::beam(&raw)?,
        Some("critical_path") => planning::critical_path(&raw)?,
        Some("cost_rollup") => planning::cost_rollup(&raw)?,
        Some("pv_system") => energy::pv_system(&raw)?,
        Some("heat_load") => energy::heat_load(&raw)?,
        Some("column_buckling") => civil::column(&raw)?,
        Some("footing") => civil::footing(&raw)?,
        Some("pallet_load") => logistics::pallet_load(&raw)?,
        Some("dilution") => chemistry::dilution(&raw)?,
        Some("rc_filter") => electronics::rc_filter(&raw)?,
        Some("led_resistor") => electronics::led_resistor(&raw)?,
        Some("divider") => electronics::divider(&raw)?,
        Some("trace_width") => board::trace_width(&raw)?,
        Some("microstrip") => board::microstrip(&raw)?,
        Some("link_budget") => radio::link_budget(&raw)?,
        Some("harness") => harness::evaluate(&raw)?,
        Some("weld_fillet") => structure::weld_fillet(&raw)?,
        Some("pid_loop") => control::pid_loop(&raw)?,
        Some("sensor_chain") => control::sensor_chain(&raw)?,
        Some("bolt_joint") => structure::bolt_joint(&raw)?,
        Some("mcu_gpio") => mcu::evaluate(&raw)?,
        _ => return Err(EngError::BadKind),
    };
    serde_json::to_string(&report).map_err(|_| EngError::BadJson)
}

#[cfg(test)]
mod kicad_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_extra;
