use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::error::{EngError, EngResult};
use crate::input::{application, list, number, optional, text};
use crate::report::{Report, check_max, finish, put};
use crate::wire::{Run, suggest};

const MAX_CONNECTIONS: usize = 128;
const NAME_MAX: usize = 48;

fn endpoint<'a>(map: &'a Value, key: &'static str) -> EngResult<&'a str> {
    let value = text(map, key)?;
    let mut parts = value.split('.');
    let valid = value.len() <= NAME_MAX
        && parts.next().is_some_and(|p| !p.is_empty())
        && parts.next().is_some_and(|p| !p.is_empty())
        && parts.next().is_none()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if valid {
        Ok(value)
    } else {
        Err(EngError::BadField(key))
    }
}

fn net_name(map: &Value) -> EngResult<&str> {
    let value = text(map, "net")?;
    let valid = !value.is_empty()
        && value.len() <= NAME_MAX
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    if valid {
        Ok(value)
    } else {
        Err(EngError::BadField("net"))
    }
}

pub fn evaluate(raw: &Value) -> EngResult<Report> {
    let items = list(raw, "connections", MAX_CONNECTIONS)?;
    let ambient = optional(raw, "ambient_c", (-40.0, 60.0), 30.0)?;
    let bundle = optional(raw, "bundle", (1.0, 200.0), items.len() as f64)?.round();
    let max_drop = optional(raw, "max_drop_pct", (0.1, 50.0), 3.0)?;
    let mut owner: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut members: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut table = Vec::new();
    let mut unsized_runs = 0.0_f64;
    let mut total_length = 0.0_f64;
    for item in items {
        let net = net_name(item)?;
        let from = endpoint(item, "from")?;
        let to = endpoint(item, "to")?;
        if from == to {
            return Err(EngError::BadField("to"));
        }
        let run = Run {
            current: number(item, "current_a", (0.0, 1000.0))?.max(0.001),
            length: number(item, "length_m", (0.01, 1000.0))?,
            volts: number(item, "voltage_v", (0.1, 1000.0))?,
            rating_c: 75.0,
            bundle,
            ambient,
        };
        for end in [from, to] {
            owner.entry(end).or_default().insert(net);
            members.entry(net).or_default().insert(end);
        }
        total_length += run.length;
        let awg = suggest(&run, max_drop);
        if awg.is_none() {
            unsized_runs += 1.0;
        }
        table.push(
            json!({"net": net, "from": from, "to": to, "current_a": run.current,
            "length_m": run.length, "suggested_awg": awg}),
        );
    }
    let conflicts = owner.values().filter(|nets| nets.len() > 1).count() as f64;
    let dangling = members.values().filter(|ends| ends.len() < 2).count() as f64;
    let checks = vec![
        check_max("pin_conflicts", conflicts, "count", 0.0),
        check_max("dangling_nets", dangling, "count", 0.0),
        check_max("unsized_connections", unsized_runs, "count", 0.0),
    ];
    let mut values = Map::new();
    put(&mut values, "connections", items.len() as f64);
    put(&mut values, "nets", members.len() as f64);
    put(&mut values, "endpoints", owner.len() as f64);
    put(&mut values, "total_wire_m", total_length);
    values.insert("table".to_owned(), Value::Array(table));
    Ok(finish(
        "harness",
        checks,
        values,
        vec![
            "a pin belonging to two different nets is a conflict, a net with one endpoint is dangling",
            "each connection is sized with the wire rules at 75 C insulation, derated for the whole harness as one bundle",
            "connector type, crimp, strain relief, bend radius and routing through moving joints are not checked",
            "ground return paths and shielding must be reviewed by a person",
        ],
        application(raw)?,
    ))
}
