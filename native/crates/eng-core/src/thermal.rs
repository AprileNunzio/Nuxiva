use serde_json::{Map, Value};

use crate::error::EngResult;
use crate::input::{application, maybe, number, optional};
use crate::report::{Report, check_max, finish, put};

pub fn evaluate(raw: &Value) -> EngResult<Report> {
    let power = number(raw, "power_w", (0.0, 100_000.0))?;
    let ambient = number(raw, "ambient_c", (-60.0, 150.0))?;
    let limit = optional(raw, "max_temp_c", (20.0, 400.0), 125.0)?;
    let rth = match maybe(raw, "rth_ja_c_w", (0.001, 1000.0))? {
        Some(total) => total,
        None => {
            number(raw, "rth_jc_c_w", (0.0, 1000.0))?
                + optional(raw, "rth_cs_c_w", (0.0, 1000.0), 0.0)?
                + number(raw, "rth_sa_c_w", (0.0, 1000.0))?
        }
    };
    let temp = ambient + power * rth;
    let mut values = Map::new();
    put(&mut values, "junction_temp_c", temp);
    put(&mut values, "total_rth_c_w", rth);
    put(
        &mut values,
        "max_rth_c_w",
        if power > 0.0 {
            (limit - ambient) / power
        } else {
            f64::MAX.min(1.0e6)
        },
    );
    Ok(finish(
        "thermal",
        vec![check_max(
            "junction_temp_c",
            temp - ambient,
            "C rise",
            limit - ambient,
        )],
        values,
        vec!["steady state, single heat path, still air unless the resistance says otherwise"],
        application(raw)?,
    ))
}
