use crate::idiolect::{DEFAULT_GUEST_TTL_S, IdiolectBook, phonetic_norm};

#[test]
fn phonetic_norm_folds_italian_dialect_variants() {
    assert_eq!(phonetic_norm("appiccia"), phonetic_norm("apicia"));
    assert_eq!(phonetic_norm("stuta"), phonetic_norm("studa"));
    assert_eq!(phonetic_norm("cucìna"), phonetic_norm("cucina"));
}

#[test]
fn evidence_gate_requires_two_auto_confirmations_before_rewriting() {
    let mut book = IdiolectBook::new();
    let now = 1_000.0;
    assert!(book.observe("nonno", "appiccia", "accendi", "deep_review", false, now));
    let (first, fixes1) = book.apply("nonno", "appiccia la luce", now + 1.0);
    assert_eq!(first, "appiccia la luce");
    assert!(fixes1.is_empty());

    assert!(book.observe(
        "nonno",
        "appiccia",
        "accendi",
        "deep_review",
        false,
        now + 2.0
    ));
    let (second, fixes2) = book.apply("nonno", "apicia la luce", now + 3.0);
    assert_eq!(second, "accendi la luce");
    assert_eq!(fixes2.len(), 1);
}

#[test]
fn manual_feedback_activates_immediately_and_isolates_per_speaker() {
    let mut book = IdiolectBook::new();
    let now = 2_000.0;
    assert!(book.observe("nonno", "stuta", "spegni", "feedback", true, now));

    let (nonno_out, _) = book.apply("nonno", "stuta la luce", now + 1.0);
    assert_eq!(nonno_out, "spegni la luce");

    let (other_out, fixes) = book.apply("anna", "stuta la luce", now + 1.0);
    assert_eq!(other_out, "stuta la luce");
    assert!(fixes.is_empty());
}

#[test]
fn repair_turn_learns_dialect_to_standard_pair() {
    let mut book = IdiolectBook::new();
    let now = 3_000.0;
    assert!(book.detect_repair("marco", "stuta la luce", now, "spegni la luce", now + 4.0));
    assert!(book.detect_repair(
        "marco",
        "stuta la luce",
        now + 20.0,
        "spegni la luce",
        now + 25.0
    ));
    let (rewritten, fixes) = book.apply("marco", "stuta il salotto", now + 30.0);
    assert_eq!(rewritten, "spegni il salotto");
    assert_eq!(fixes.len(), 1);
}

#[test]
fn guest_profile_expires_and_prunes_cleanly() {
    let mut book = IdiolectBook::new();
    let now = 5_000.0;
    assert!(book.observe("guest-abc", "stuta", "spegni", "feedback", true, now));
    let (active, _) = book.apply("guest-abc", "stuta la tv", now + 10.0);
    assert_eq!(active, "spegni la tv");

    let expired_at = now + DEFAULT_GUEST_TTL_S + 1.0;
    let (expired, fixes) = book.apply("guest-abc", "stuta la tv", expired_at);
    assert_eq!(expired, "stuta la tv");
    assert!(fixes.is_empty());
    assert_eq!(book.prune_expired(expired_at), 1);
}

#[test]
fn prosody_adapts_end_silence_for_slow_and_fast_speakers() {
    let mut book = IdiolectBook::new();
    let now = 6_000.0;
    for _ in 0..6 {
        assert!(book.observe_prosody("lento", 3, 2.5, Some("it"), now));
        assert!(book.observe_prosody("veloce", 12, 2.5, Some("it"), now));
    }
    assert!(book.end_silence("lento", now) >= 0.88);
    assert!(book.end_silence("veloce", now) <= 0.55);
}

#[test]
fn rejection_disables_entry_and_drops_confidence() {
    let mut book = IdiolectBook::new();
    let now = 7_000.0;
    assert!(book.observe("luca", "appiccia", "accendi", "feedback", true, now));
    assert!(book.reject("luca", "appiccia", now + 1.0));
    let (out, fixes) = book.apply("luca", "appiccia la radio", now + 2.0);
    assert_eq!(out, "appiccia la radio");
    assert!(fixes.is_empty());
}
