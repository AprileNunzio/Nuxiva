use std::f64::consts::PI;

use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, number, optional};
use crate::report::{Report, check_max, check_min, finish, put};

#[derive(Debug)]
pub struct Gauge {
    pub awg: u8,
    pub amps: [f64; 3],
}

pub const GAUGES: [Gauge; 14] = [
    Gauge {
        awg: 22,
        amps: [3.0, 3.0, 5.0],
    },
    Gauge {
        awg: 20,
        amps: [5.0, 5.0, 8.0],
    },
    Gauge {
        awg: 18,
        amps: [7.0, 7.0, 14.0],
    },
    Gauge {
        awg: 16,
        amps: [10.0, 10.0, 18.0],
    },
    Gauge {
        awg: 14,
        amps: [15.0, 20.0, 25.0],
    },
    Gauge {
        awg: 12,
        amps: [20.0, 25.0, 30.0],
    },
    Gauge {
        awg: 10,
        amps: [30.0, 35.0, 40.0],
    },
    Gauge {
        awg: 8,
        amps: [40.0, 50.0, 55.0],
    },
    Gauge {
        awg: 6,
        amps: [55.0, 65.0, 75.0],
    },
    Gauge {
        awg: 4,
        amps: [70.0, 85.0, 95.0],
    },
    Gauge {
        awg: 3,
        amps: [85.0, 100.0, 110.0],
    },
    Gauge {
        awg: 2,
        amps: [95.0, 115.0, 130.0],
    },
    Gauge {
        awg: 1,
        amps: [110.0, 130.0, 150.0],
    },
    Gauge {
        awg: 0,
        amps: [125.0, 150.0, 170.0],
    },
];

const AMBIENT: [(f64, [f64; 3]); 6] = [
    (35.0, [0.91, 0.94, 0.96]),
    (40.0, [0.82, 0.88, 0.91]),
    (45.0, [0.71, 0.82, 0.87]),
    (50.0, [0.58, 0.75, 0.82]),
    (55.0, [0.41, 0.67, 0.76]),
    (60.0, [0.29, 0.58, 0.71]),
];
const RHO_20: f64 = 1.7241e-8;
const ALPHA: f64 = 0.00393;
const WORKING_TEMP_C: f64 = 60.0;

#[must_use]
pub fn area_mm2(awg: u8) -> f64 {
    let diameter = 0.127 * 92.0_f64.powf((36.0 - f64::from(awg)) / 39.0);
    PI / 4.0 * diameter * diameter
}

fn bundle_factor(count: f64) -> f64 {
    match count {
        c if c <= 3.0 => 1.0,
        c if c <= 6.0 => 0.8,
        c if c <= 9.0 => 0.7,
        c if c <= 20.0 => 0.5,
        c if c <= 30.0 => 0.45,
        c if c <= 40.0 => 0.4,
        _ => 0.35,
    }
}

fn ambient_factor(celsius: f64, column: usize) -> f64 {
    if celsius <= 30.0 {
        return 1.0;
    }
    AMBIENT
        .iter()
        .find(|(limit, _)| celsius <= *limit)
        .and_then(|(_, f)| f.get(column).copied())
        .unwrap_or(0.0)
}

#[must_use]
pub fn resistance_ohm(awg: u8, length_m: f64) -> f64 {
    let rho = RHO_20 * (1.0 + ALPHA * (WORKING_TEMP_C - 20.0));
    rho * length_m / (area_mm2(awg) * 1.0e-6)
}

#[derive(Debug)]
pub struct Run {
    pub current: f64,
    pub length: f64,
    pub volts: f64,
    pub rating_c: f64,
    pub bundle: f64,
    pub ambient: f64,
}

#[must_use]
pub fn derated(awg: u8, run: &Run) -> Option<f64> {
    let column = match run.rating_c.round() as i64 {
        60 => 0,
        75 => 1,
        90 => 2,
        _ => return None,
    };
    let gauge = GAUGES.iter().find(|g| g.awg == awg)?;
    Some(
        gauge.amps.get(column).copied()?
            * bundle_factor(run.bundle)
            * ambient_factor(run.ambient, column),
    )
}

#[must_use]
pub fn drop_pct(awg: u8, run: &Run) -> f64 {
    run.current * 2.0 * resistance_ohm(awg, run.length) / run.volts * 100.0
}

#[must_use]
pub fn suggest(run: &Run, max_drop: f64) -> Option<u8> {
    GAUGES.iter().map(|g| g.awg).find(|&awg| {
        derated(awg, run).is_some_and(|a| a >= run.current) && drop_pct(awg, run) <= max_drop
    })
}

pub fn evaluate(raw: &Value) -> EngResult<Report> {
    let awg_raw = number(raw, "awg", (0.0, 40.0))?;
    let awg = u8::try_from(awg_raw.round() as i64).map_err(|_| EngError::BadField("awg"))?;
    let run = Run {
        current: number(raw, "current_a", (0.001, 1000.0))?,
        length: number(raw, "length_m", (0.01, 1000.0))?,
        volts: number(raw, "voltage_v", (0.1, 1000.0))?,
        rating_c: optional(raw, "insulation_c", (60.0, 90.0), 75.0)?,
        bundle: optional(raw, "bundle", (1.0, 200.0), 1.0)?.round(),
        ambient: optional(raw, "ambient_c", (-40.0, 60.0), 30.0)?,
    };
    let max_drop = optional(raw, "max_drop_pct", (0.1, 50.0), 3.0)?;
    let ampacity = derated(awg, &run).ok_or(EngError::UnknownItem("gauge"))?;
    let drop = drop_pct(awg, &run);
    let resistance = 2.0 * resistance_ohm(awg, run.length);
    let mut values = Map::new();
    put(&mut values, "area_mm2", area_mm2(awg));
    put(&mut values, "ampacity_a", ampacity);
    put(&mut values, "round_trip_resistance_ohm", resistance);
    put(&mut values, "voltage_drop_v", run.current * resistance);
    put(
        &mut values,
        "power_loss_w",
        run.current * run.current * resistance,
    );
    if let Some(better) = suggest(&run, max_drop) {
        put(&mut values, "suggested_awg", f64::from(better));
    }
    Ok(finish(
        "wire",
        vec![
            check_min("ampacity_a", ampacity, "A", run.current),
            check_max("voltage_drop_pct", drop, "%", max_drop),
        ],
        values,
        vec![
            "copper conductor at 60 C working temperature",
            "ampacity from the common raceway tables, small gauges at the protection limit, derated for ambient and bundle",
            "round trip length is twice the one way length",
            "AWG 0 means 1/0",
        ],
        application(raw)?,
    ))
}
