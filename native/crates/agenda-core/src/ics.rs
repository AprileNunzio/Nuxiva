use crate::error::{AgendaError, AgendaResult};
use crate::rrule::Rule;
use crate::time::{DAY, Minute, days_from_civil, valid};

pub const MAX_EVENTS: usize = 20_000;
const MAX_TEXT: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub start: Minute,
    pub end: Minute,
    pub all_day: bool,
    pub busy: bool,
    pub rule: Option<Rule>,
    pub exdates: Vec<Minute>,
    pub recurrence_id: Option<Minute>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Property<'a> {
    name: String,
    params: &'a str,
    value: &'a str,
}

fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        match (line.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => lines.push(line.to_owned()),
        }
    }
    lines
}

fn property(line: &str) -> Option<Property<'_>> {
    let mut quoted = false;
    let colon = line.char_indices().find(|(_, c)| {
        if *c == '"' {
            quoted = !quoted;
        }
        *c == ':' && !quoted
    })?;
    let (head, value) = (line.get(..colon.0)?, line.get(colon.0.saturating_add(1)..)?);
    let (name, params) = head.split_once(';').unwrap_or((head, ""));
    Some(Property {
        name: name.to_ascii_uppercase(),
        params,
        value,
    })
}

#[must_use]
pub fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else if !c.is_control() {
            out.push(c);
        }
    }
    out.chars().take(MAX_TEXT).collect()
}

fn digits(text: &str, from: usize, len: usize) -> Option<i64> {
    let part = text.get(from..from.checked_add(len)?)?;
    part.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| part.parse().ok())
        .flatten()
}

#[must_use]
pub fn parse_stamp(value: &str, utc_offset: i64) -> Option<(Minute, bool)> {
    let (y, m, d) = (
        digits(value, 0, 4)?,
        digits(value, 4, 2)?,
        digits(value, 6, 2)?,
    );
    if value.len() == 8 {
        return valid(y, m, d, 0, 0).then(|| (Minute::at(days_from_civil(y, m, d), 0), true));
    }
    if value.get(8..9)? != "T" {
        return None;
    }
    let (h, min) = (digits(value, 9, 2)?, digits(value, 11, 2)?);
    if !valid(y, m, d, h, min) {
        return None;
    }
    let local = Minute::at(
        days_from_civil(y, m, d),
        h.saturating_mul(60).saturating_add(min),
    );
    Some((
        if value.ends_with('Z') {
            local.plus(utc_offset)
        } else {
            local
        },
        false,
    ))
}

#[must_use]
pub fn parse_duration(value: &str) -> Option<i64> {
    let body = value.strip_prefix('+').unwrap_or(value).strip_prefix('P')?;
    let mut total: i64 = 0;
    let mut number = String::new();
    for c in body.chars() {
        match c {
            '0'..='9' => number.push(c),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = number.parse().ok()?;
                number.clear();
                let unit = match c {
                    'W' => DAY.saturating_mul(7),
                    'D' => DAY,
                    'H' => 60,
                    'M' => 1,
                    _ => 0,
                };
                total = total.saturating_add(n.saturating_mul(unit));
            }
            _ => return None,
        }
    }
    (number.is_empty() && (0..=DAY.saturating_mul(366)).contains(&total)).then_some(total)
}

#[derive(Default)]
struct Draft {
    uid: String,
    summary: String,
    location: String,
    start: Option<(Minute, bool)>,
    end: Option<Minute>,
    duration: Option<i64>,
    rule: Option<String>,
    exdates: Vec<Minute>,
    recurrence_id: Option<Minute>,
    cancelled: bool,
    transparent: bool,
}

impl Draft {
    fn apply(&mut self, p: &Property<'_>, offset: i64) {
        match p.name.as_str() {
            "UID" => self.uid = unescape(p.value),
            "SUMMARY" => self.summary = unescape(p.value),
            "LOCATION" => self.location = unescape(p.value),
            "DTSTART" => self.start = parse_stamp(p.value, offset),
            "DTEND" => self.end = parse_stamp(p.value, offset).map(|(m, _)| m),
            "DURATION" => self.duration = parse_duration(p.value),
            "RRULE" => self.rule = Some(p.value.to_owned()),
            "EXDATE" => self.exdates.extend(
                p.value
                    .split(',')
                    .filter_map(|v| parse_stamp(v, offset))
                    .map(|(m, _)| m),
            ),
            "RECURRENCE-ID" => self.recurrence_id = parse_stamp(p.value, offset).map(|(m, _)| m),
            "STATUS" => self.cancelled = p.value.eq_ignore_ascii_case("CANCELLED"),
            "TRANSP" => self.transparent = p.value.eq_ignore_ascii_case("TRANSPARENT"),
            _ => {}
        }
    }

    fn finish(self, offset: i64) -> Option<Event> {
        let (start, all_day) = self.start?;
        let default = if all_day { DAY } else { 60 };
        let end = self
            .end
            .or_else(|| self.duration.map(|d| start.plus(d)))
            .unwrap_or_else(|| start.plus(default));
        let end = if end <= start {
            start.plus(default)
        } else {
            end
        };
        let rule = match self.rule {
            Some(text) => Some(Rule::parse(&text, |v| {
                parse_stamp(v, offset).map(|(m, _)| m)
            })?),
            None => None,
        };
        Some(Event {
            uid: self.uid,
            summary: self.summary,
            location: self.location,
            start,
            end,
            all_day,
            busy: !self.transparent,
            rule,
            exdates: self.exdates,
            recurrence_id: self.recurrence_id,
            cancelled: self.cancelled,
        })
    }
}

pub fn parse(text: &str, utc_offset: i64) -> AgendaResult<Vec<Event>> {
    let lines = unfold(text);
    if !lines
        .iter()
        .any(|l| l.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR"))
    {
        return Err(AgendaError::Malformed);
    }
    let mut events = Vec::new();
    let mut draft: Option<Draft> = None;
    let mut depth = 0usize;
    for line in &lines {
        let Some(p) = property(line) else { continue };
        match (p.name.as_str(), p.value.to_ascii_uppercase().as_str()) {
            ("BEGIN", "VEVENT") if depth == 0 => draft = Some(Draft::default()),
            ("BEGIN", _) if draft.is_some() => depth = depth.saturating_add(1),
            ("END", "VEVENT") if depth == 0 => {
                if let Some(event) = draft.take().and_then(|d| d.finish(utc_offset)) {
                    events.push(event);
                    if events.len() > MAX_EVENTS {
                        return Err(AgendaError::Budget);
                    }
                }
            }
            ("END", _) if draft.is_some() => depth = depth.saturating_sub(1),
            _ if depth == 0 => {
                if let Some(d) = draft.as_mut() {
                    d.apply(&p, utc_offset);
                }
            }
            _ => {}
        }
    }
    let moved: Vec<(String, Minute)> = events
        .iter()
        .filter_map(|e| e.recurrence_id.map(|r| (e.uid.clone(), r)))
        .collect();
    for event in events.iter_mut().filter(|e| e.recurrence_id.is_none()) {
        event.exdates.extend(
            moved
                .iter()
                .filter(|(uid, _)| *uid == event.uid)
                .map(|(_, r)| *r),
        );
    }
    events.retain(|e| !e.cancelled);
    Ok(events)
}
