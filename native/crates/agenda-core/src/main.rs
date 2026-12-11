#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

use agenda_core::{
    AgendaError, AgendaResult, Hours, Invite, Minute, conflicts, expand, free, parse, render,
};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_JOB_BYTES: u64 = 24 << 20;
const MAX_WINDOW_DAYS: i64 = 400;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    calendars: Vec<String>,
    from: String,
    to: String,
    #[serde(default)]
    utc_offset_minutes: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkHours {
    #[serde(default = "nine")]
    start: String,
    #[serde(default = "six")]
    end: String,
    #[serde(default = "weekdays")]
    weekdays: Vec<u8>,
    #[serde(default = "thirty")]
    min_minutes: i64,
}

fn nine() -> String {
    "09:00".to_owned()
}
fn six() -> String {
    "18:00".to_owned()
}
fn weekdays() -> Vec<u8> {
    vec![0, 1, 2, 3, 4]
}
const fn thirty() -> i64 {
    30
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Job {
    Agenda { window: Window },
    Free { window: Window, hours: WorkHours },
    Invite { invite: Invite },
}

fn clock(text: &str) -> AgendaResult<i64> {
    let (h, m) = text.split_once(':').ok_or(AgendaError::Invalid("hours"))?;
    let (h, m): (i64, i64) = (
        h.parse().map_err(|_| AgendaError::Invalid("hours"))?,
        m.parse().map_err(|_| AgendaError::Invalid("hours"))?,
    );
    if !(0..=24).contains(&h) || !(0..=59).contains(&m) {
        return Err(AgendaError::Invalid("hours"));
    }
    Ok(h.saturating_mul(60).saturating_add(m).min(1440))
}

fn load(window: &Window) -> AgendaResult<(Vec<agenda_core::Instance>, Minute, Minute)> {
    let from = Minute::parse_iso(&window.from).ok_or(AgendaError::Invalid("from"))?;
    let to = Minute::parse_iso(&window.to).ok_or(AgendaError::Invalid("to"))?;
    if to <= from
        || to.days().saturating_sub(from.days()) > MAX_WINDOW_DAYS
        || !(-900..=900).contains(&window.utc_offset_minutes)
    {
        return Err(AgendaError::Invalid("window"));
    }
    if window.calendars.len() > 32 {
        return Err(AgendaError::Budget);
    }
    let mut events = Vec::new();
    for text in &window.calendars {
        events.extend(parse(text, window.utc_offset_minutes)?);
    }
    Ok((expand(&events, from, to), from, to))
}

fn handle(job: Job) -> AgendaResult<Value> {
    Ok(match job {
        Job::Agenda { window } => {
            let (instances, _, _) = load(&window)?;
            json!({"status": "success", "events": instances, "conflicts": conflicts(&instances)})
        }
        Job::Free { window, hours } => {
            let (instances, from, to) = load(&window)?;
            let (start, end) = (clock(&hours.start)?, clock(&hours.end)?);
            if end <= start
                || hours.weekdays.iter().any(|d| *d > 6)
                || !(5..=1440).contains(&hours.min_minutes)
            {
                return Err(AgendaError::Invalid("hours"));
            }
            let rules = Hours {
                start,
                end,
                weekdays: hours.weekdays,
                min_minutes: hours.min_minutes,
            };
            json!({"status": "success", "slots": free(&instances, from, to, &rules)})
        }
        Job::Invite { invite } => json!({"status": "success", "ics": render(&invite)?}),
    })
}

fn run() -> AgendaResult<Value> {
    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_JOB_BYTES.saturating_add(1))
        .read_to_string(&mut raw)
        .map_err(|_| AgendaError::Malformed)?;
    if u64::try_from(raw.len()).unwrap_or(u64::MAX) > MAX_JOB_BYTES {
        return Err(AgendaError::Budget);
    }
    handle(serde_json::from_str(&raw).map_err(|_| AgendaError::Malformed)?)
}

fn main() -> ExitCode {
    let (value, code) = match run() {
        Ok(value) => (value, ExitCode::SUCCESS),
        Err(error) => (
            json!({"status": "error", "error": error.to_string()}),
            ExitCode::from(2),
        ),
    };
    let mut out = std::io::stdout().lock();
    drop(writeln!(out, "{value}"));
    code
}
