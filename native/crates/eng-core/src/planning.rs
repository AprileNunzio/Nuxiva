use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::error::{EngError, EngResult};
use crate::input::{application, list, maybe, number, optional, text};
use crate::report::{Report, check_max, finish, put};

const MAX_TASKS: usize = 128;
const NAME_MAX: usize = 48;

struct Task<'a> {
    days: f64,
    after: Vec<&'a str>,
}

fn name<'a>(map: &'a Value, key: &'static str) -> EngResult<&'a str> {
    let value = text(map, key)?;
    if value.is_empty() || value.len() > NAME_MAX {
        return Err(EngError::BadField(key));
    }
    Ok(value)
}

fn tasks(raw: &Value) -> EngResult<BTreeMap<&str, Task<'_>>> {
    let mut found = BTreeMap::new();
    for item in list(raw, "tasks", MAX_TASKS)? {
        let id = name(item, "id")?;
        let after = match item.get("after") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(ids)) if ids.len() <= MAX_TASKS => ids
                .iter()
                .map(|v| v.as_str().ok_or(EngError::BadField("after")))
                .collect::<EngResult<Vec<_>>>()?,
            Some(_) => return Err(EngError::BadField("after")),
        };
        let task = Task {
            days: number(item, "days", (0.0, 3650.0))?,
            after,
        };
        if found.insert(id, task).is_some() {
            return Err(EngError::BadField("id"));
        }
    }
    for task in found.values() {
        if task.after.iter().any(|id| !found.contains_key(id)) {
            return Err(EngError::BadField("after"));
        }
    }
    Ok(found)
}

fn order<'a>(found: &BTreeMap<&'a str, Task<'a>>) -> EngResult<Vec<&'a str>> {
    let mut done: Vec<&str> = Vec::with_capacity(found.len());
    while done.len() < found.len() {
        let ready: Vec<&str> = found
            .iter()
            .filter(|(id, task)| {
                !done.contains(id) && task.after.iter().all(|before| done.contains(before))
            })
            .map(|(id, _)| *id)
            .collect();
        if ready.is_empty() {
            return Err(EngError::BadField("after"));
        }
        done.extend(ready);
    }
    Ok(done)
}

pub fn critical_path(raw: &Value) -> EngResult<Report> {
    let found = tasks(raw)?;
    let sequence = order(&found)?;
    let deadline = maybe(raw, "deadline_days", (0.0, 36_500.0))?;
    let mut early: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for id in &sequence {
        if let Some(task) = found.get(id) {
            let start = task
                .after
                .iter()
                .filter_map(|before| early.get(before).map(|e| e.1))
                .fold(0.0_f64, f64::max);
            early.insert(id, (start, start + task.days));
        }
    }
    let total = early.values().map(|e| e.1).fold(0.0_f64, f64::max);
    let mut late: BTreeMap<&str, f64> = BTreeMap::new();
    for id in sequence.iter().rev() {
        let finish = found
            .iter()
            .filter(|(_, task)| task.after.contains(id))
            .filter_map(|(next, task)| late.get(next).map(|l| l - task.days))
            .fold(total, f64::min);
        late.insert(id, finish);
    }
    let mut rows = Vec::new();
    let mut critical = Vec::new();
    for id in &sequence {
        let (start, end) = early.get(id).copied().unwrap_or_default();
        let slack = late.get(id).copied().unwrap_or(total) - end;
        if slack.abs() < 1.0e-9 {
            critical.push(Value::String((*id).to_owned()));
        }
        rows.push(json!({"id": id, "start": start, "end": end, "slack": slack.max(0.0)}));
    }
    let mut values = Map::new();
    put(&mut values, "total_days", total);
    put(&mut values, "tasks", found.len() as f64);
    values.insert("critical_path".to_owned(), Value::Array(critical));
    values.insert("schedule".to_owned(), Value::Array(rows));
    Ok(finish(
        "critical_path",
        vec![check_max(
            "total_days",
            total,
            "d",
            deadline.unwrap_or(total),
        )],
        values,
        vec![
            "durations are single point estimates in working days with no uncertainty",
            "tasks start as soon as every predecessor ends, resources are assumed unlimited",
            "a cycle or an unknown predecessor is rejected, not repaired",
            "durations must come from the people who will do the work or from cited benchmarks",
        ],
        application(raw)?,
    ))
}

pub fn cost_rollup(raw: &Value) -> EngResult<Report> {
    let items = list(raw, "items", 200)?;
    let contingency = optional(raw, "contingency_pct", (0.0, 100.0), 10.0)?;
    let budget = maybe(raw, "budget", (0.0, 1.0e12))?;
    let mut lines = Vec::new();
    let mut total = 0.0_f64;
    let mut lead = 0.0_f64;
    for item in items {
        let label = name(item, "name")?;
        let quantity = number(item, "qty", (0.0, 1.0e6))?;
        let price = number(item, "unit_price", (0.0, 1.0e9))?;
        let days = optional(item, "lead_days", (0.0, 3650.0), 0.0)?;
        let line = quantity * price;
        total += line;
        lead = lead.max(days);
        lines.push((label, line, days));
    }
    let rows: Vec<Value> = lines
        .iter()
        .map(|(label, line, days)| {
            let share = if total > 0.0 {
                line / total * 100.0
            } else {
                0.0
            };
            json!({"name": label, "line_total": (line * 100.0).round() / 100.0,
                "share_pct": (share * 100.0).round() / 100.0, "lead_days": days})
        })
        .collect();
    let with_margin = total * (1.0 + contingency / 100.0);
    let mut values = Map::new();
    put(&mut values, "subtotal", total);
    put(&mut values, "total_with_contingency", with_margin);
    put(&mut values, "max_lead_days", lead);
    values.insert("lines".to_owned(), Value::Array(rows));
    Ok(finish(
        "cost_rollup",
        vec![check_max(
            "total_with_contingency",
            with_margin,
            "currency",
            budget.unwrap_or(with_margin),
        )],
        values,
        vec![
            "all prices are in one currency and come from the cited sources at the stated date",
            "taxes, shipping, duties, tooling and labour are not included unless entered as items",
            "contingency is a flat percentage on the subtotal",
            "lead time is the longest single item, not a schedule",
        ],
        application(raw)?,
    ))
}
