use serde_json::{Map, Value};

use crate::error::{EngError, EngResult};
use crate::input::{application, list, number};
use crate::report::{Report, check_max, check_rule, finish, put};

const FLASH: [i64; 6] = [6, 7, 8, 9, 10, 11];
const NO_PIN: [i64; 6] = [20, 24, 28, 29, 30, 31];
const INPUT_ONLY: [i64; 4] = [34, 35, 36, 39];
const STRAPPING: [i64; 5] = [0, 2, 5, 12, 15];
const ADC2: [i64; 10] = [0, 2, 4, 12, 13, 14, 15, 25, 26, 27];
const MAX_PINS: usize = 40;
const DRIVE_MA: f64 = 12.0;
const TOTAL_MA: f64 = 600.0;
const MAX_GPIO: f64 = 39.0;

pub fn evaluate(raw: &Value) -> EngResult<Report> {
    let wifi = raw.get("wifi").and_then(Value::as_bool).unwrap_or(false);
    let (mut checks, mut seen, mut total) = (Vec::new(), Vec::<i64>::new(), 0.0);
    for pin in list(raw, "pins", MAX_PINS)? {
        let gpio = number(pin, "gpio", (0.0, MAX_GPIO))?.round() as i64;
        let usage = pin
            .get("use")
            .and_then(Value::as_str)
            .ok_or(EngError::BadField("use"))?;
        let output = matches!(usage, "output" | "pwm" | "i2c" | "spi" | "uart");
        checks.push(check_rule("pin_exists", !NO_PIN.contains(&gpio), false));
        checks.push(check_rule("pin_not_flash", !FLASH.contains(&gpio), false));
        checks.push(check_rule("pin_unique", !seen.contains(&gpio), false));
        checks.push(check_rule(
            "pin_can_output",
            !(output && INPUT_ONLY.contains(&gpio)),
            false,
        ));
        checks.push(check_rule(
            "pin_not_strapping",
            true,
            STRAPPING.contains(&gpio),
        ));
        checks.push(check_rule(
            "adc2_free_of_wifi",
            !(usage == "adc" && wifi && ADC2.contains(&gpio)),
            false,
        ));
        seen.push(gpio);
        let draw = pin.get("current_ma").and_then(Value::as_f64).unwrap_or(0.0);
        if !(0.0..=1000.0).contains(&draw) {
            return Err(EngError::BadField("current_ma"));
        }
        total += draw;
        checks.push(check_max("gpio_current_ma", draw, "mA", DRIVE_MA));
    }
    checks.push(check_max("total_gpio_current_ma", total, "mA", TOTAL_MA));
    let mut values = Map::new();
    put(&mut values, "pins_used", seen.len() as f64);
    put(&mut values, "total_gpio_current_ma", total);
    Ok(finish(
        "mcu_gpio",
        checks,
        values,
        vec![
            "classic ESP32 module, 3.3 V logic, not 5 V tolerant",
            "strapping pins are allowed but flagged: external pull levels at boot can stop the board starting",
            "drive current above 12 mA per pin and 600 mA total needs a driver stage",
        ],
        application(raw)?,
    ))
}
