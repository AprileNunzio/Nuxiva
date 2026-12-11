use agenda_core::Minute;
use serde::{Deserialize, Serialize};

use crate::error::{SocialError, SocialResult};
use crate::platform::Platform;

pub const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cadence {
    pub platform: Platform,
    pub per_week: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanRequest {
    pub start: String,
    pub days: u16,
    pub cadence: Vec<Cadence>,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub when: String,
    pub platform: Platform,
    pub item: String,
}

fn validate(request: &PlanRequest) -> SocialResult<Minute> {
    let start = Minute::parse_iso(&request.start).ok_or(SocialError::Invalid("start"))?;
    if !(1..=90).contains(&request.days) {
        return Err(SocialError::Invalid("days"));
    }
    if request.cadence.is_empty()
        || request.cadence.len() > 8
        || request
            .cadence
            .iter()
            .any(|c| !(1..=21).contains(&c.per_week))
    {
        return Err(SocialError::Invalid("cadence"));
    }
    if request.items.is_empty()
        || request.items.len() > 200
        || request
            .items
            .iter()
            .any(|i| i.trim().is_empty() || i.chars().count() > 300)
    {
        return Err(SocialError::Invalid("items"));
    }
    Ok(start)
}

pub fn plan(request: &PlanRequest) -> SocialResult<Vec<Entry>> {
    let start = validate(request)?;
    let days = i64::from(request.days);
    let mut slots: Vec<(Minute, Platform)> = Vec::new();
    for cadence in &request.cadence {
        let total = days
            .saturating_mul(i64::from(cadence.per_week))
            .saturating_add(6)
            .div_euclid(7)
            .max(1);
        let times = cadence.platform.slots();
        for k in 0..total {
            let day = start
                .days()
                .saturating_add(k.saturating_mul(days).div_euclid(total));
            let index = usize::try_from(k)
                .unwrap_or(0)
                .checked_rem(times.len())
                .unwrap_or(0);
            let minute = times.get(index).copied().unwrap_or(600);
            let when = Minute::at(day, minute);
            if when >= start {
                slots.push((when, cadence.platform));
            }
        }
    }
    slots.sort_unstable();
    slots.dedup();
    slots.truncate(MAX_ENTRIES);
    Ok(slots
        .into_iter()
        .enumerate()
        .map(|(i, (when, platform))| Entry {
            when: when.iso(),
            platform,
            item: request
                .items
                .get(i.checked_rem(request.items.len()).unwrap_or(0))
                .cloned()
                .unwrap_or_default(),
        })
        .collect())
}
