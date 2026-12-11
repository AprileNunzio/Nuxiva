use crate::{
    AgendaError, Hours, Invite, Minute, civil_from_days, conflicts, days_from_civil, expand, fold,
    free, parse, parse_duration, render, weekday,
};

const CAL: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:standup\r\nSUMMARY:Riunione\\, squadra\r\nDTSTART:20261207T090000\r\nDTEND:20261207T093000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=6\r\nEXDATE:20261209T090000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:standup\r\nRECURRENCE-ID:20261211T090000\r\nSUMMARY:Riunione spostata\r\nDTSTART:20261211T110000\r\nDTEND:20261211T113000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:pranzo\r\nSUMMARY:Pranzo con un nome molto lungo che va a\r\n  capo\r\nDTSTART:20261211T100000Z\r\nDURATION:PT1H30M\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:ferie\r\nSUMMARY:Ferie\r\nDTSTART;VALUE=DATE:20261214\r\nDTEND;VALUE=DATE:20261216\r\nTRANSP:TRANSPARENT\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:annullato\r\nSUMMARY:Annullato\r\nDTSTART:20261208T150000\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:mese\r\nSUMMARY:Ultimo venerdi\r\nDTSTART:20261127T170000\r\nRRULE:FREQ=MONTHLY;BYDAY=-1FR;UNTIL=20270301T000000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

fn at(text: &str) -> Minute {
    Minute::parse_iso(text).expect("iso")
}

#[test]
fn civil_calendar_round_trips() {
    for days in [-1000, 0, 1, 365, 11_016, 20_798, 60_000] {
        let (y, m, d) = civil_from_days(days);
        assert_eq!(days_from_civil(y, m, d), days);
    }
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(weekday(days_from_civil(2026, 12, 11)), 4);
    assert_eq!(at("2026-12-11T09:30").iso(), "2026-12-11T09:30");
    assert!(Minute::parse_iso("2026-02-30").is_none());
}

#[test]
fn durations_parse() {
    assert_eq!(parse_duration("PT1H30M"), Some(90));
    assert_eq!(parse_duration("P1W"), Some(10_080));
    assert_eq!(parse_duration("P1DT2H"), Some(1_560));
    assert_eq!(parse_duration("1H"), None);
}

#[test]
fn calendar_expands_rules_overrides_and_utc() {
    let events = parse(CAL, 60).expect("parse");
    assert!(events.iter().all(|e| e.uid != "annullato"));
    let week = expand(&events, at("2026-12-07"), at("2026-12-13"));
    let summary: Vec<(String, String)> = week
        .iter()
        .map(|i| (i.start.clone(), i.summary.clone()))
        .collect();
    assert_eq!(
        summary,
        vec![
            (
                "2026-12-07T09:00".to_owned(),
                "Riunione, squadra".to_owned()
            ),
            (
                "2026-12-11T11:00".to_owned(),
                "Riunione spostata".to_owned()
            ),
            (
                "2026-12-11T11:00".to_owned(),
                "Pranzo con un nome molto lungo che va a capo".to_owned()
            ),
        ]
    );
    let pranzo = week.iter().find(|i| i.uid == "pranzo").expect("pranzo");
    assert_eq!(pranzo.end, "2026-12-11T12:30");
    let rest = expand(&events, at("2026-12-13"), at("2026-12-20"));
    assert_eq!(rest.iter().filter(|i| i.uid == "standup").count(), 3);
    assert!(
        rest.iter()
            .any(|i| i.uid == "ferie" && i.all_day && !i.busy)
    );
    let months = expand(&events, at("2026-12-01"), at("2027-04-01"));
    let fridays: Vec<&str> = months
        .iter()
        .filter(|i| i.uid == "mese")
        .map(|i| i.start.as_str())
        .collect();
    assert_eq!(
        fridays,
        ["2026-12-25T17:00", "2027-01-29T17:00", "2027-02-26T17:00"]
    );
}

#[test]
fn conflicts_and_free_slots() {
    let events = parse(CAL, 60).expect("parse");
    let day = expand(&events, at("2026-12-11"), at("2026-12-12"));
    let clash = conflicts(&day);
    assert_eq!(clash.len(), 1);
    assert_eq!(clash[0].start, "2026-12-11T11:00");
    let hours = Hours {
        start: 9 * 60,
        end: 18 * 60,
        weekdays: vec![0, 1, 2, 3, 4],
        min_minutes: 60,
    };
    let slots = free(&day, at("2026-12-11"), at("2026-12-12"), &hours);
    let spans: Vec<(&str, &str)> = slots
        .iter()
        .map(|s| (s.start.as_str(), s.end.as_str()))
        .collect();
    assert_eq!(
        spans,
        [
            ("2026-12-11T09:00", "2026-12-11T11:00"),
            ("2026-12-11T12:30", "2026-12-11T18:00")
        ]
    );
    let weekend = free(&[], at("2026-12-12"), at("2026-12-14"), &hours);
    assert!(weekend.is_empty());
}

#[test]
fn malformed_and_hostile_input_is_contained() {
    assert_eq!(parse("ciao", 0), Err(AgendaError::Malformed));
    let bad = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261301T000000\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20261201T090000\nRRULE:FREQ=SECONDLY\nEND:VEVENT\nBEGIN:VEVENT\nSUMMARY:\u{7}campanello\nDTSTART:20261201T090000\nRRULE:FREQ=DAILY;INTERVAL=1\nEND:VEVENT\nEND:VCALENDAR";
    let events = parse(bad, 0).expect("parse");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].summary, "campanello");
    let year = expand(&events, at("2026-12-01"), at("2027-12-01"));
    assert_eq!(year.len(), 365);
}

#[test]
fn invites_are_escaped_and_folded() {
    let invite = Invite {
        uid: "abc-123@nuxiva".to_owned(),
        stamp: "2026-12-11T10:00".to_owned(),
        start: "2026-12-15T15:00".to_owned(),
        end: "2026-12-15T16:00".to_owned(),
        summary: "Revisione; budget, 2027".to_owned(),
        location: String::new(),
        description: "Riga uno\nRiga due ".repeat(10),
        organizer: "nunzio@example.com".to_owned(),
        attendees: vec!["anna@example.com".to_owned()],
    };
    let ics = render(&invite).expect("render");
    assert!(ics.contains(concat!(r"SUMMARY:Revisione\; budget\, 2027", "\r\n")));
    assert!(ics.contains("ATTENDEE;ROLE=REQ-PARTICIPANT;RSVP=TRUE:mailto:anna@example.com\r\n"));
    assert!(ics.split("\r\n").all(|l| l.len() <= 75));
    let back = parse(&ics, 0).expect("reparse");
    assert_eq!(back[0].summary, "Revisione; budget, 2027");
    let mut hostile = invite.clone();
    hostile.attendees = vec!["x@y.com\r\nATTENDEE:mailto:evil@z.com".to_owned()];
    assert_eq!(render(&hostile), Err(AgendaError::Invalid("email")));
    let mut backwards = invite;
    backwards.end = "2026-12-15T14:00".to_owned();
    assert_eq!(render(&backwards), Err(AgendaError::Invalid("invite")));
    assert_eq!(fold("a").as_str(), "a\r\n");
}
