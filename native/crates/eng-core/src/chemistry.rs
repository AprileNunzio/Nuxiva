use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, maybe, number};
use crate::report::{Report, check_max, finish, put};

pub fn dilution(raw: &Value) -> EngResult<Report> {
    let stock = number(raw, "stock_concentration", (1.0e-9, 1.0e9))?;
    let target = number(raw, "target_concentration", (1.0e-9, 1.0e9))?;
    let volume = number(raw, "final_volume_ml", (0.001, 1.0e9))?;
    let limit = maybe(raw, "max_concentration", (1.0e-9, 1.0e9))?;
    if target > stock {
        return Err(EngError::BadField("target_concentration"));
    }
    let stock_volume = target * volume / stock;
    let mut values = Map::new();
    put(&mut values, "stock_ml", stock_volume);
    put(&mut values, "solvent_ml", volume - stock_volume);
    put(&mut values, "dilution_factor", stock / target);
    Ok(finish(
        "dilution",
        vec![check_max(
            "target_concentration",
            target,
            "units",
            limit.unwrap_or(target),
        )],
        values,
        vec![
            "volumes are assumed additive, which is not exact for strong solutions or mixtures of solvents",
            "concentration units are whatever the caller uses, the same for stock and target",
            "chemical compatibility, reaction heat, toxicity and storage are not checked",
            "hazardous substances need the safety data sheet and a qualified person",
        ],
        application(raw)?,
    ))
}
