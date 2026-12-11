use serde::Serialize;

use crate::ics::Event;
use crate::rrule::occurrences;
use crate::time::{Minute, weekday};

pub const MAX_INSTANCES: usize = 5_000;
const EXPANSION_CAP: usize = 200_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Instance {
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub busy: bool,
    #[serde(skip)]
    pub from: Minute,
    #[serde(skip)]
    pub to: Minute,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Slot {
    pub start: String,
    pub end: String,
    pub minutes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflict {
    pub first: String,
    pub second: String,
    pub start: String,
    pub end: String,
}

fn instance(event: &Event, start: Minute) -> Instance {
    let length = event.end.0.saturating_sub(event.start.0);
    let end = start.plus(length);
    Instance {
        uid: event.uid.clone(),
        summary: event.summary.clone(),
        location: event.location.clone(),
        start: start.iso(),
        end: end.iso(),
        all_day: event.all_day,
        busy: event.busy,
        from: start,
        to: end,
    }
}

#[must_use]
pub fn expand(events: &[Event], from: Minute, to: Minute) -> Vec<Instance> {
    let mut out = Vec::new();
    for event in events {
        let length = event.end.0.saturating_sub(event.start.0);
        let starts = match &event.rule {
            Some(rule) => occurrences(event.start, rule, to, EXPANSION_CAP),
            None => vec![event.start],
        };
        for start in starts {
            if start.plus(length) > from && start < to && !event.exdates.contains(&start) {
                out.push(instance(event, start));
            }
        }
    }
    out.sort_by(|a, b| (a.from, a.to, &a.summary).cmp(&(b.from, b.to, &b.summary)));
    out.truncate(MAX_INSTANCES);
    out
}

fn merged(instances: &[Instance]) -> Vec<(Minute, Minute)> {
    let mut busy: Vec<(Minute, Minute)> = instances
        .iter()
        .filter(|i| i.busy)
        .map(|i| (i.from, i.to))
        .collect();
    busy.sort_unstable();
    let mut out: Vec<(Minute, Minute)> = Vec::with_capacity(busy.len());
    for (start, end) in busy {
        match out.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hours {
    pub start: i64,
    pub end: i64,
    pub weekdays: Vec<u8>,
    pub min_minutes: i64,
}

#[must_use]
pub fn free(instances: &[Instance], from: Minute, to: Minute, hours: &Hours) -> Vec<Slot> {
    let busy = merged(instances);
    let mut slots = Vec::new();
    let mut day = from.days();
    while day <= to.days() && slots.len() < MAX_INSTANCES {
        if hours.weekdays.contains(&weekday(day)) {
            let mut cursor = Minute::at(day, hours.start).max(from);
            let close = Minute::at(day, hours.end).min(to);
            for (start, end) in &busy {
                if *end <= cursor || *start >= close {
                    continue;
                }
                if start.0.saturating_sub(cursor.0) >= hours.min_minutes {
                    slots.push(Slot {
                        start: cursor.iso(),
                        end: start.iso(),
                        minutes: start.0.saturating_sub(cursor.0),
                    });
                }
                cursor = cursor.max(*end);
            }
            if close.0.saturating_sub(cursor.0) >= hours.min_minutes {
                slots.push(Slot {
                    start: cursor.iso(),
                    end: close.iso(),
                    minutes: close.0.saturating_sub(cursor.0),
                });
            }
        }
        day = day.saturating_add(1);
    }
    slots
}

#[must_use]
pub fn conflicts(instances: &[Instance]) -> Vec<Conflict> {
    let busy: Vec<&Instance> = instances.iter().filter(|i| i.busy && !i.all_day).collect();
    let mut out = Vec::new();
    for (index, first) in busy.iter().enumerate() {
        for second in busy.iter().skip(index.saturating_add(1)) {
            if second.from >= first.to {
                break;
            }
            out.push(Conflict {
                first: first.summary.clone(),
                second: second.summary.clone(),
                start: second.from.iso(),
                end: first.to.min(second.to).iso(),
            });
            if out.len() >= 200 {
                return out;
            }
        }
    }
    out
}
