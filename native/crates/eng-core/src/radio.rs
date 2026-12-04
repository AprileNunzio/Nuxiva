use serde_json::{Map, Value};

use crate::error::EngResult;
use crate::input::{application, number, optional};
use crate::report::{Report, check_min, finish, put};

pub fn link_budget(raw: &Value) -> EngResult<Report> {
    let tx = number(raw, "tx_dbm", (-30.0, 40.0))?;
    let tx_gain = optional(raw, "tx_gain_dbi", (-10.0, 40.0), 0.0)?;
    let rx_gain = optional(raw, "rx_gain_dbi", (-10.0, 40.0), 0.0)?;
    let freq = number(raw, "freq_mhz", (0.1, 100_000.0))?;
    let distance = number(raw, "distance_km", (0.001, 100_000.0))?;
    let sensitivity = number(raw, "rx_sensitivity_dbm", (-160.0, 0.0))?;
    let extra = optional(raw, "extra_loss_db", (0.0, 100.0), 10.0)?;
    let required = optional(raw, "margin_required_db", (0.0, 60.0), 10.0)?;
    let path = 32.44 + 20.0 * distance.log10() + 20.0 * freq.log10();
    let received = tx + tx_gain + rx_gain - path - extra;
    let margin = received - sensitivity;
    let mut values = Map::new();
    put(&mut values, "free_space_loss_db", path);
    put(&mut values, "received_dbm", received);
    put(&mut values, "margin_db", margin);
    Ok(finish(
        "link_budget",
        vec![check_min("margin_db", margin, "dB", required)],
        values,
        vec![
            "free space path loss with a flat extra loss for walls, vegetation, cables and fading",
            "line of sight, no multipath and no interference",
            "receiver sensitivity must come from the datasheet for the chosen data rate",
            "radio transmission is regulated: power, band and duty cycle must follow local rules",
        ],
        application(raw)?,
    ))
}
