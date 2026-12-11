use serde::Deserialize;

use crate::error::{AgendaError, AgendaResult};
use crate::time::{Minute, civil_from_days};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invite {
    pub uid: String,
    pub stamp: String,
    pub start: String,
    pub end: String,
    pub summary: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub organizer: String,
    #[serde(default)]
    pub attendees: Vec<String>,
}

#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str(r"\\"),
            ';' => out.push_str(r"\;"),
            ',' => out.push_str(r"\,"),
            '\n' => out.push_str(r"\n"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

#[must_use]
pub fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len().saturating_add(8));
    let mut width = 0usize;
    for c in line.chars() {
        let size = c.len_utf8();
        if width.saturating_add(size) > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width = width.saturating_add(size);
    }
    out.push_str("\r\n");
    out
}

fn stamp(minute: Minute) -> String {
    let (y, m, d) = civil_from_days(minute.days());
    let mod_day = minute.minute_of_day();
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}00",
        mod_day.div_euclid(60),
        mod_day.rem_euclid(60)
    )
}

fn email(value: &str) -> bool {
    let Some((user, domain)) = value.split_once('@') else {
        return false;
    };
    (1..=64).contains(&user.len())
        && domain.contains('.')
        && (3..=190).contains(&domain.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+' | b'@'))
}

fn token(value: &str) -> bool {
    (1..=200).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'@'))
}

pub fn render(invite: &Invite) -> AgendaResult<String> {
    let parse = |v: &str| Minute::parse_iso(v).ok_or(AgendaError::Invalid("time"));
    let (start, end, now) = (
        parse(&invite.start)?,
        parse(&invite.end)?,
        parse(&invite.stamp)?,
    );
    if end <= start
        || !token(&invite.uid)
        || invite.summary.trim().is_empty()
        || invite.summary.chars().count() > 200
    {
        return Err(AgendaError::Invalid("invite"));
    }
    if invite.attendees.len() > 50
        || !invite
            .attendees
            .iter()
            .chain(std::iter::once(&invite.organizer))
            .filter(|a| !a.is_empty())
            .all(|a| email(a))
    {
        return Err(AgendaError::Invalid("email"));
    }
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//Nuxiva//Agenda//IT".to_owned(),
        "METHOD:REQUEST".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        format!("UID:{}", invite.uid),
        format!("DTSTAMP:{}", stamp(now)),
        format!("DTSTART:{}", stamp(start)),
        format!("DTEND:{}", stamp(end)),
        format!("SUMMARY:{}", escape(&invite.summary)),
    ];
    if !invite.location.is_empty() {
        lines.push(format!("LOCATION:{}", escape(&invite.location)));
    }
    if !invite.description.is_empty() {
        lines.push(format!("DESCRIPTION:{}", escape(&invite.description)));
    }
    if !invite.organizer.is_empty() {
        lines.push(format!("ORGANIZER:mailto:{}", invite.organizer));
    }
    lines.extend(
        invite
            .attendees
            .iter()
            .map(|a| format!("ATTENDEE;ROLE=REQ-PARTICIPANT;RSVP=TRUE:mailto:{a}")),
    );
    lines.extend(["END:VEVENT".to_owned(), "END:VCALENDAR".to_owned()]);
    Ok(lines.iter().map(|l| fold(l)).collect())
}
