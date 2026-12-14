use std::collections::BTreeMap;

use crate::{BeliefState, CausalGraph, EpisodicIndex, RouteDecision, TruthValue, evaluate_cycle};

#[test]
fn belnap_quaternary_logic_detects_sensor_conflict() {
    assert_eq!(
        TruthValue::True.combine_evidence(TruthValue::False),
        TruthValue::Conflict
    );
    assert_eq!(
        TruthValue::Unknown.combine_evidence(TruthValue::True),
        TruthValue::True
    );
    assert_eq!(TruthValue::Conflict.logical_not(), TruthValue::Conflict);

    let belief = BeliefState::from_pairs(vec![
        ("marco".to_string(), 0.48),
        ("luca".to_string(), 0.45),
        ("guest".to_string(), 0.07),
    ]);
    assert_eq!(belief.truth_for("marco", 0.70, 0.20), TruthValue::Conflict);
    assert!(belief.entropy() > 0.9);
}

#[test]
fn spreading_activation_infers_cold_outside_and_car_arrival_zero_tokens() {
    let graph = CausalGraph::with_core_priors();
    let mut facts = BTreeMap::new();
    facts.insert("heavy_coat".to_string(), TruthValue::True);
    facts.insert("car_approaching".to_string(), TruthValue::True);
    facts.insert("is_environment_in_danger".to_string(), TruthValue::False);
    facts.insert("is_person_in_danger".to_string(), TruthValue::False);

    let report = evaluate_cycle(&graph, &facts, &BTreeMap::new(), 0.15);
    assert_eq!(report.route, RouteDecision::LocalReflex);
    assert!(report.saved_llm_call);
    assert!(report.total_inquiries > 20);
    assert!(report.activations.iter().any(|a| a.node == "cold_outside"));
    assert!(
        report
            .activations
            .iter()
            .any(|a| a.node == "check_home_heating")
    );
    assert!(
        report
            .activations
            .iter()
            .any(|a| a.node == "prewarm_entry_camera")
    );
}

#[test]
fn p0_safety_danger_preempts_everything() {
    let graph = CausalGraph::with_core_priors();
    let mut facts = BTreeMap::new();
    facts.insert("smoke_alarm".to_string(), TruthValue::True);
    facts.insert("is_environment_in_danger".to_string(), TruthValue::True);

    let report = evaluate_cycle(&graph, &facts, &BTreeMap::new(), 0.9);
    assert_eq!(report.route, RouteDecision::ImmediateSafety);
    assert!(report.saved_llm_call);
}

#[test]
fn conflict_routes_to_clarification_and_high_novelty_to_llm() {
    let graph = CausalGraph::with_core_priors();
    let mut conflict_facts = BTreeMap::new();
    conflict_facts.insert("is_person_known".to_string(), TruthValue::Conflict);
    let r_conf = evaluate_cycle(&graph, &conflict_facts, &BTreeMap::new(), 0.2);
    assert_eq!(r_conf.route, RouteDecision::AskUserClarification);
    assert_eq!(r_conf.conflict_count, 1);

    let r_llm = evaluate_cycle(&graph, &BTreeMap::new(), &BTreeMap::new(), 0.85);
    assert_eq!(r_llm.route, RouteDecision::CallLlm);
    assert!(!r_llm.saved_llm_call);
}

#[test]
fn hebbian_reinforcement_and_episodic_index_track_savings() {
    let mut graph = CausalGraph::with_core_priors();
    graph.upsert_edge("custom_cue", "custom_action", 0.4, "distilled");
    let boosted = graph.reinforce("custom_cue", "custom_action", true);
    assert!(boosted.is_some_and(|w| w > 0.45));

    let mut idx = EpisodicIndex::default();
    idx.record_sighting("angelika", "living_room", &["marco".to_string()], 100.0);
    idx.record_sighting("angelika", "kitchen", &["marco".to_string()], 200.0);
    assert_eq!(idx.recall("angelika").map(|e| e.sightings), Some(2));
    assert_eq!(
        idx.top_companions("angelika", 1),
        vec![("marco".to_string(), 2)]
    );
    idx.record_cycle(true);
    idx.record_cycle(true);
    idx.record_cycle(false);
    assert!(idx.token_savings_pct() > 60.0);
}
