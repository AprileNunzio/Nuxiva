use serde_json::{Map, Value};

use crate::error::EngResult;
use crate::input::{application, number, optional};
use crate::report::{Report, check_max, finish, put};

fn grid(pallet: f64, side: f64) -> f64 {
    (pallet / side).floor()
}

pub fn pallet_load(raw: &Value) -> EngResult<Report> {
    let (bl, bw, bh) = (
        number(raw, "box_length_cm", (1.0, 500.0))?,
        number(raw, "box_width_cm", (1.0, 500.0))?,
        number(raw, "box_height_cm", (1.0, 500.0))?,
    );
    let box_kg = number(raw, "box_kg", (0.001, 2000.0))?;
    let (pl, pw) = (
        number(raw, "pallet_length_cm", (20.0, 500.0))?,
        number(raw, "pallet_width_cm", (20.0, 500.0))?,
    );
    let max_height = number(raw, "max_height_cm", (1.0, 1000.0))?;
    let max_kg = number(raw, "max_load_kg", (1.0, 100_000.0))?;
    let overhang = optional(raw, "overhang_cm", (0.0, 10.0), 0.0)?;
    let (pl, pw) = (pl + overhang, pw + overhang);
    let straight = grid(pl, bl) * grid(pw, bw);
    let turned = grid(pl, bw) * grid(pw, bl);
    let per_layer = straight.max(turned);
    let layers = (max_height / bh).floor();
    let by_space = per_layer * layers;
    let by_weight = (max_kg / box_kg).floor();
    let boxes = by_space.min(by_weight);
    let mut values = Map::new();
    put(&mut values, "boxes_per_layer", per_layer);
    put(&mut values, "layers", layers);
    put(&mut values, "boxes_by_space", by_space);
    put(&mut values, "boxes_by_weight", by_weight);
    put(&mut values, "boxes", boxes);
    put(&mut values, "load_kg", boxes * box_kg);
    put(
        &mut values,
        "floor_fill_pct",
        per_layer * bl * bw / (pl * pw) * 100.0,
    );
    Ok(finish(
        "pallet_load",
        vec![check_max("load_kg", boxes * box_kg, "kg", max_kg)],
        values,
        vec![
            "one box orientation per layer, the better of the two, with no interlocking pattern",
            "the load is limited by whichever of space and weight runs out first",
            "pallet weight, stacking strength of the boxes, stability and carrier rules are not checked",
            "protective packaging needs a drop and vibration test on the real product",
        ],
        application(raw)?,
    ))
}
