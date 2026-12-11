use crate::time::{Minute, civil_from_days, days_from_civil, days_in_month, weekday};

pub const MAX_PERIODS: i64 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub freq: Freq,
    pub interval: i64,
    pub count: Option<u32>,
    pub until: Option<Minute>,
    pub by_day: Vec<(i8, u8)>,
    pub by_month_day: Vec<i8>,
}

const DAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

fn by_day(value: &str) -> Option<(i8, u8)> {
    let code = value.get(value.len().checked_sub(2)?..)?;
    let day = u8::try_from(DAYS.iter().position(|d| *d == code)?).ok()?;
    let prefix = value.get(..value.len().checked_sub(2)?)?;
    let ordinal = if prefix.is_empty() {
        0
    } else {
        prefix.trim_start_matches('+').parse::<i8>().ok()?
    };
    (-5..=5).contains(&ordinal).then_some((ordinal, day))
}

impl Rule {
    pub fn parse(text: &str, until: impl Fn(&str) -> Option<Minute>) -> Option<Self> {
        let mut rule = Self {
            freq: Freq::Daily,
            interval: 1,
            count: None,
            until: None,
            by_day: Vec::new(),
            by_month_day: Vec::new(),
        };
        let mut freq = None;
        for part in text.split(';') {
            let (key, value) = part.split_once('=')?;
            match key.to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = Some(match value.to_ascii_uppercase().as_str() {
                        "DAILY" => Freq::Daily,
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        _ => return None,
                    });
                }
                "INTERVAL" => {
                    rule.interval = value
                        .parse::<i64>()
                        .ok()
                        .filter(|i| (1..=1000).contains(i))?;
                }
                "COUNT" => {
                    rule.count = Some(
                        value
                            .parse::<u32>()
                            .ok()
                            .filter(|c| (1..=10_000).contains(c))?,
                    );
                }
                "UNTIL" => rule.until = Some(until(value)?),
                "BYDAY" => {
                    rule.by_day = value.split(',').map(by_day).collect::<Option<Vec<_>>>()?;
                }
                "BYMONTHDAY" => {
                    rule.by_month_day = value
                        .split(',')
                        .map(|v| {
                            v.parse::<i8>()
                                .ok()
                                .filter(|d| *d != 0 && (-31..=31).contains(d))
                        })
                        .collect::<Option<Vec<_>>>()?;
                }
                _ => {}
            }
        }
        rule.freq = freq?;
        Some(rule)
    }
}

fn month_days(year: i64, month: i64, rule: &Rule, start_day: i64) -> Vec<i64> {
    let first = days_from_civil(year, month, 1);
    let length = days_in_month(year, month);
    let mut days: Vec<i64> = if !rule.by_month_day.is_empty() {
        rule.by_month_day
            .iter()
            .map(|d| {
                if *d > 0 {
                    i64::from(*d)
                } else {
                    length.saturating_add(1).saturating_add(i64::from(*d))
                }
            })
            .filter(|d| (1..=length).contains(d))
            .map(|d| first.saturating_add(d).saturating_sub(1))
            .collect()
    } else if !rule.by_day.is_empty() {
        let all: Vec<i64> = (0..length).map(|o| first.saturating_add(o)).collect();
        rule.by_day
            .iter()
            .flat_map(|(ordinal, wd)| {
                let matching: Vec<i64> =
                    all.iter().copied().filter(|d| weekday(*d) == *wd).collect();
                match *ordinal {
                    0 => matching,
                    n if n > 0 => matching
                        .get(usize::from(n.unsigned_abs()).saturating_sub(1))
                        .copied()
                        .into_iter()
                        .collect(),
                    n => matching
                        .iter()
                        .rev()
                        .nth(usize::from(n.unsigned_abs()).saturating_sub(1))
                        .copied()
                        .into_iter()
                        .collect(),
                }
            })
            .collect()
    } else {
        (start_day <= length)
            .then(|| first.saturating_add(start_day).saturating_sub(1))
            .into_iter()
            .collect()
    };
    days.sort_unstable();
    days.dedup();
    days
}

fn period_days(rule: &Rule, start: Minute, index: i64) -> Vec<i64> {
    let base = start.days();
    let step = index.saturating_mul(rule.interval);
    let (y, m, d) = civil_from_days(base);
    match rule.freq {
        Freq::Daily => {
            let day = base.saturating_add(step);
            (rule.by_day.is_empty() || rule.by_day.iter().any(|(_, wd)| *wd == weekday(day)))
                .then_some(day)
                .into_iter()
                .collect()
        }
        Freq::Weekly => {
            let monday = base
                .saturating_sub(i64::from(weekday(base)))
                .saturating_add(step.saturating_mul(7));
            let wanted: Vec<u8> = if rule.by_day.is_empty() {
                vec![weekday(base)]
            } else {
                rule.by_day.iter().map(|(_, wd)| *wd).collect()
            };
            let mut days: Vec<i64> = wanted
                .into_iter()
                .map(|wd| monday.saturating_add(i64::from(wd)))
                .collect();
            days.sort_unstable();
            days.dedup();
            days
        }
        Freq::Monthly => {
            let months = m.saturating_sub(1).saturating_add(step);
            month_days(
                y.saturating_add(months.div_euclid(12)),
                months.rem_euclid(12).saturating_add(1),
                rule,
                d,
            )
        }
        Freq::Yearly => {
            let year = y.saturating_add(step);
            (d <= days_in_month(year, m))
                .then(|| days_from_civil(year, m, d))
                .into_iter()
                .collect()
        }
    }
}

#[must_use]
pub fn occurrences(start: Minute, rule: &Rule, until_window: Minute, cap: usize) -> Vec<Minute> {
    let mut out = Vec::new();
    let mut emitted: u32 = 0;
    let time = start.minute_of_day();
    for index in 0..MAX_PERIODS {
        for day in period_days(rule, start, index) {
            let when = Minute::at(day, time);
            if when < start {
                continue;
            }
            if rule.until.is_some_and(|u| when > u)
                || when > until_window
                || rule.count.is_some_and(|c| emitted >= c)
                || out.len() >= cap
            {
                return out;
            }
            emitted = emitted.saturating_add(1);
            out.push(when);
        }
    }
    out
}
