use crate::{Action, Desk, IncidentError, MAX_GROUPS, STORM, fingerprint, mask};

#[test]
fn volatile_parts_are_masked() {
    let first = mask("Errore 404 su /srv/app/job_123/out.log id=9f8e7d6c5b4a");
    let second = mask("Errore 500 su /tmp/x/job_999/out.log id=11112222aaaa");
    assert_eq!(first, second);
    assert!(first.contains("<path>"));
}

#[test]
fn different_errors_stay_different() {
    assert_ne!(
        fingerprint("mail", "connessione rifiutata dal server"),
        fingerprint("mail", "credenziali non valide")
    );
    assert_ne!(
        fingerprint("mail", "connessione rifiutata dal server"),
        fingerprint("calendar", "connessione rifiutata dal server")
    );
}

#[test]
fn mask_is_bounded_and_uses_first_lines_only() {
    let long = "parola ".repeat(500);
    assert!(mask(&long).len() <= crate::MAX_SHAPE);
    let text = "uno\ndue\ntre\nquattro";
    assert!(!mask(text).contains("quattro"));
}

#[test]
fn same_failure_groups_with_a_count() {
    let mut desk = Desk::new();
    let first = desk
        .record("tasks", "timeout dopo 30 secondi", 1)
        .expect("record");
    let second = desk
        .record("tasks", "timeout dopo 45 secondi", 2)
        .expect("record");
    assert!(first.fresh && !second.fresh);
    assert_eq!(first.fingerprint, second.fingerprint);
    assert_eq!(second.count, 2);
    let open = desk.open();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].first_day, 1);
    assert_eq!(open[0].last_day, 2);
}

#[test]
fn open_groups_are_sorted_by_frequency() {
    let mut desk = Desk::new();
    desk.record("a", "uno", 1).expect("record");
    for _ in 0..3 {
        desk.record("a", "due", 1).expect("record");
    }
    assert_eq!(desk.open()[0].shape, "due |");
}

#[test]
fn retry_happens_once_and_only_when_safe() {
    let mut desk = Desk::new();
    let print = desk
        .record("tasks", "errore", 1)
        .expect("record")
        .fingerprint;
    assert_eq!(desk.decide(&print, false).expect("decide"), Action::Person);
    assert_eq!(desk.decide(&print, true).expect("decide"), Action::Retry);
    assert_eq!(desk.decide(&print, true).expect("decide"), Action::Person);
}

#[test]
fn recovered_is_quiet_until_it_happens_again() {
    let mut desk = Desk::new();
    let print = desk
        .record("tasks", "errore", 1)
        .expect("record")
        .fingerprint;
    desk.recovered(&print).expect("recovered");
    assert_eq!(desk.decide(&print, true).expect("decide"), Action::Quiet);
    assert!(desk.open().is_empty());
    desk.record("tasks", "errore", 2).expect("record");
    assert_eq!(desk.decide(&print, false).expect("decide"), Action::Person);
}

#[test]
fn a_storm_goes_to_the_person() {
    let mut desk = Desk::new();
    let mut print = String::new();
    for _ in 0..STORM {
        print = desk
            .record("tasks", "errore", 1)
            .expect("record")
            .fingerprint;
    }
    assert_eq!(desk.decide(&print, true).expect("decide"), Action::Person);
}

#[test]
fn unknown_and_invalid_inputs_are_refused() {
    let mut desk = Desk::new();
    assert!(matches!(
        desk.decide("zz", true),
        Err(IncidentError::Unknown)
    ));
    assert!(matches!(desk.recovered("zz"), Err(IncidentError::Unknown)));
    assert!(matches!(
        desk.record("Bad Source", "x", 1),
        Err(IncidentError::Invalid("source"))
    ));
    assert!(desk.record("", "x", 1).is_err());
}

#[test]
fn the_desk_is_bounded() {
    let mut desk = Desk::new();
    for index in 0..MAX_GROUPS {
        desk.record(
            "a",
            &format!(
                "errore tipo{}x",
                "z".repeat(index % 7) + &"q".repeat(index / 7)
            ),
            1,
        )
        .expect("record");
    }
    assert!(matches!(
        desk.record("a", "completamente nuovo", 1),
        Err(IncidentError::Full)
    ));
}

#[test]
fn state_roundtrips_and_rejects_garbage() {
    let mut desk = Desk::new();
    desk.record("tasks", "errore", 1).expect("record");
    let text = desk.to_json().expect("json");
    assert_eq!(Desk::from_json(&text).expect("back"), desk);
    assert!(Desk::from_json("{\"groups\":[],\"x\":1}").is_err());
    assert!(Desk::from_json(&" ".repeat(crate::MAX_STATE_BYTES + 1)).is_err());
    let forged = text.replace("\"retries\":0", "\"retries\":9");
    assert!(Desk::from_json(&forged).is_err());
}
