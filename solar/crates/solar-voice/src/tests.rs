use super::*;

#[test]
fn intents_in_all_languages() {
    assert_eq!(parse_intent("Ferma", Language::It), Intent::Stop);
    assert_eq!(
        parse_intent("new  project", Language::En),
        Intent::NewProject
    );
    assert_eq!(parse_intent("annule", Language::Fr), Intent::Cancel);
    assert_eq!(parse_intent("Procede", Language::Es), Intent::Confirm);
    assert_eq!(parse_intent("annulla", Language::En), Intent::Unknown);
    assert_eq!(
        parse_intent("ferma tutto e cancella", Language::It),
        Intent::Unknown
    );
}

#[test]
fn transcript_sanitized() {
    assert_eq!(
        sanitize_transcript("  ciao\u{202E}\0 mondo ").expect("t"),
        "ciao mondo"
    );
    assert!(sanitize_transcript("   ").is_err());
    assert!(sanitize_transcript(&"a".repeat(MAX_TRANSCRIPT_CHARS + 1)).is_err());
}

#[test]
fn audio_stays_local_by_default() {
    let policy = AudioPolicy::default();
    assert!(!policy.may_leave_pc(true));
    let cloud = AudioPolicy {
        allow_cloud_transcription: true,
        ..policy
    };
    assert!(!cloud.may_leave_pc(false));
    assert!(cloud.may_leave_pc(true));
    assert!(!policy.store_recordings);
}

#[test]
fn session_state_machine() {
    let mut s = VoiceSession::new();
    s.start(0).expect("s");
    assert!(s.start(1).is_err());
    s.finish(100).expect("f");
    assert_eq!(s.phase(), Phase::Processing);
    s.done();
    s.start(0).expect("s");
    assert!(s.finish(40_000).is_err());
    assert_eq!(s.phase(), Phase::Idle);
    assert!(s.finish(0).is_err());
}
