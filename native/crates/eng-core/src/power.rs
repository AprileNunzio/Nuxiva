use serde_json::{Map, Value};

use crate::error::EngResult;
use crate::input::{application, list, maybe, number, optional};
use crate::report::{Report, check_max, check_min, finish, put};

const FUSES: [f64; 19] = [
    1.0, 2.0, 3.0, 5.0, 7.5, 10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0, 125.0,
    150.0, 200.0, 250.0,
];
const FUSE_FACTOR: f64 = 1.25;
const MAX_LOADS: usize = 128;

#[must_use]
pub fn standard_fuse(amps: f64) -> Option<f64> {
    FUSES.iter().copied().find(|f| *f >= amps)
}

pub fn evaluate(raw: &Value) -> EngResult<Report> {
    let battery = raw.get("battery").unwrap_or(&Value::Null);
    let volts = number(battery, "voltage_v", (1.0, 1000.0))?;
    let capacity = number(battery, "capacity_ah", (0.01, 100_000.0))?;
    let usable = optional(battery, "usable_pct", (10.0, 100.0), 80.0)? / 100.0;
    let efficiency = optional(raw, "efficiency", (0.3, 1.0), 0.9)?;
    let (mut average, mut peak) = (0.0, 0.0);
    for load in list(raw, "loads", MAX_LOADS)? {
        let (v, a) = (
            number(load, "voltage_v", (0.1, 1000.0))?,
            number(load, "current_a", (0.0, 10_000.0))?,
        );
        let duty = optional(load, "duty", (0.0, 1.0), 1.0)?;
        let top = optional(load, "peak_current_a", (0.0, 10_000.0), a)?.max(a);
        average += v * a * duty;
        peak += v * top;
    }
    let (average_a, peak_a) = (average / (volts * efficiency), peak / (volts * efficiency));
    let runtime = capacity * usable / average_a.max(f64::EPSILON);
    let mut checks = Vec::new();
    if let Some(limit) = maybe(raw, "min_runtime_h", (0.001, 100_000.0))? {
        checks.push(check_min("runtime_h", runtime, "h", limit));
    }
    if let Some(c_rate) = maybe(battery, "max_discharge_c", (0.1, 1000.0))? {
        checks.push(check_max("peak_current_a", peak_a, "A", c_rate * capacity));
    }
    let mut values = Map::new();
    put(&mut values, "average_power_w", average / efficiency);
    put(&mut values, "peak_power_w", peak / efficiency);
    put(&mut values, "average_current_a", average_a);
    put(&mut values, "peak_current_a", peak_a);
    put(&mut values, "runtime_h", runtime);
    put(&mut values, "peak_c_rate", peak_a / capacity);
    if let Some(fuse) = standard_fuse(peak_a * FUSE_FACTOR) {
        put(&mut values, "suggested_fuse_a", fuse);
    }
    if checks.is_empty() {
        checks.push(check_max("peak_c_rate", peak_a / capacity, "C", 100.0));
    }
    Ok(finish(
        "power_budget",
        checks,
        values,
        vec![
            "loads are summed as power and converted through one efficiency",
            "usable capacity is a fraction of the nominal one",
            "fuse is the next standard value above 125 percent of the peak battery current",
        ],
        application(raw)?,
    ))
}
