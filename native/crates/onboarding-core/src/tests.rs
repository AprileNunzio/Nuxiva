use crate::{
    GateReason, OnboardingSession, Phase, ReasoningAction, detect_name_collisions,
    gate_onboarding_audio, phonetic_signature, reason_next_step, resolve_relation_policy,
    spelling_variants,
};

#[test]
fn single_unknown_locks_track_and_requires_consent() {
    let mut s = OnboardingSession::start(
        "s1".into(),
        "marco".into(),
        "Angelika".into(),
        "angelika".into(),
        "sorella".into(),
        &[42],
        100.0,
    );
    assert_eq!(s.phase, Phase::PendingConsent);
    assert_eq!(s.locked_track_id, Some(42));
    assert!(!s.can_persist());
    s.set_consent(true, 105.0);
    assert_eq!(s.phase, Phase::Active);
    assert!(s.can_persist());
}

#[test]
fn multiple_unknowns_force_disambiguation() {
    let s = OnboardingSession::start(
        "s2".into(),
        "marco".into(),
        "Sofia".into(),
        "sofia".into(),
        String::new(),
        &[10, 11],
        100.0,
    );
    assert_eq!(s.phase, Phase::DisambiguateTarget);
    assert_eq!(s.locked_track_id, None);
}

#[test]
fn consent_timeout_aborts_ephemerally() {
    let mut s = OnboardingSession::start(
        "s3".into(),
        "marco".into(),
        "Luca".into(),
        "luca".into(),
        String::new(),
        &[7],
        100.0,
    );
    assert_eq!(s.check_ttl(195.0), Phase::Aborted);
    assert!(!s.can_persist());
}

#[test]
fn presenter_exclusion_gate_rejects_presenter_voice() {
    let presenter = vec![1.0_f32, 0.0, 0.0, 0.0];
    let same = vec![0.95_f32, 0.31, 0.0, 0.0];
    let rejected = gate_onboarding_audio(&same, Some(&presenter), 22.0, 0.0, 2.0, false, true);
    assert!(!rejected.accept_voice);
    assert_eq!(rejected.reason, GateReason::PresenterVoiceDetected);

    let other = vec![0.0_f32, 1.0, 0.0, 0.0];
    let accepted = gate_onboarding_audio(&other, Some(&presenter), 22.0, 0.0, 2.5, false, true);
    assert!(accepted.accept_voice);
    assert_eq!(accepted.reason, GateReason::Accepted);
    assert!(accepted.quality_score > 0.5);
}

#[test]
fn dynamic_phonetic_collision_and_spelling_for_any_name() {
    assert_eq!(
        phonetic_signature("Angelika"),
        phonetic_signature("Angelica")
    );
    assert_eq!(phonetic_signature("Sofia"), phonetic_signature("Sophia"));
    assert_eq!(
        phonetic_signature("Cristian"),
        phonetic_signature("Christian")
    );

    let variants = spelling_variants("Angelika");
    assert_eq!(
        variants,
        vec!["Angelika".to_string(), "Angelica".to_string()]
    );

    let existing = vec![("angelica".to_string(), "Angelica Rossi".to_string())];
    let hits = detect_name_collisions("Angelika", &existing);
    assert_eq!(hits, vec!["angelica".to_string()]);
}

#[test]
fn epistemic_reasoner_asks_lastname_on_collision_then_spelling_then_topics() {
    let mut s = OnboardingSession::start(
        "s4".into(),
        "marco".into(),
        "Angelika".into(),
        "angelika".into(),
        "sorella".into(),
        &[3],
        100.0,
    );
    s.set_consent(true, 102.0);
    s.mark_trait_observed("glasses", 103.0);

    let existing = vec![("angelica".to_string(), "Angelica Bianchi".to_string())];
    let d1 = reason_next_step(&s, &existing, 0);
    assert_eq!(d1.action, ReasoningAction::AskLastName);
    assert!(d1.self_answered.iter().any(|x| x == "vision:glasses"));

    s.mark_slot_filled("last_name", 106.0);
    let d2 = reason_next_step(&s, &existing, 4);
    assert_eq!(d2.action, ReasoningAction::AskSpelling);
    assert_eq!(d2.candidates.len(), 2);

    s.mark_slot_filled("spelling", 110.0);
    let d3 = reason_next_step(&s, &existing, 5);
    assert_eq!(d3.action, ReasoningAction::AskTopic);
    assert_eq!(d3.topic, "mood");

    s.set_chat_opt_out(true, 112.0);
    let d4 = reason_next_step(&s, &existing, 2);
    assert_eq!(d4.action, ReasoningAction::SilentObserve);
}

#[test]
fn relation_policy_inherits_permissions_with_zero_trust_cap() {
    let sister_from_owner = resolve_relation_policy("sorella", "owner", "critical");
    assert_eq!(sister_from_owner.role, "family");
    assert_eq!(sister_from_owner.authorization, "home");
    assert_eq!(sister_from_owner.canonical_relation, "fratello");
    assert_eq!(sister_from_owner.inverse_relation, "fratello");

    let sister_from_guest = resolve_relation_policy("sorella", "guest", "info");
    assert_eq!(sister_from_guest.role, "family");
    assert_eq!(sister_from_guest.authorization, "info");

    let mom_from_owner = resolve_relation_policy("madre", "owner", "critical");
    assert_eq!(mom_from_owner.canonical_relation, "madre");
    assert_eq!(mom_from_owner.inverse_relation, "figlio");
    assert_eq!(mom_from_owner.authorization, "personal");
}
