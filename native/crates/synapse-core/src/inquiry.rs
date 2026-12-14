use std::collections::{BTreeMap, BTreeSet};

use crate::graph::{ActivatedNode, CausalGraph};
use crate::logic::TruthValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    P0Critical = 0,
    P1Foreground = 1,
    P2Background = 2,
}

impl Priority {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::P0Critical => "p0_critical",
            Self::P1Foreground => "p1_foreground",
            Self::P2Background => "p2_background",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InquiryItem {
    pub key: String,
    pub ring: u8,
    pub priority: Priority,
    pub truth: TruthValue,
    pub confidence: f32,
    pub answer_source: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteDecision {
    ImmediateSafety,
    LocalReflex,
    SilentBackground,
    AskUserClarification,
    CallLlm,
}

impl RouteDecision {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ImmediateSafety => "immediate_safety",
            Self::LocalReflex => "local_reflex",
            Self::SilentBackground => "silent_background",
            Self::AskUserClarification => "ask_user_clarification",
            Self::CallLlm => "call_llm",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationReport {
    pub route: RouteDecision,
    pub uncertainty: f32,
    pub saved_llm_call: bool,
    pub total_inquiries: usize,
    pub resolved_count: usize,
    pub conflict_count: usize,
    pub unknown_count: usize,
    pub inquiries: Vec<InquiryItem>,
    pub activations: Vec<ActivatedNode>,
    pub spawned_background: Vec<String>,
}

const CORE_INQUIRIES: &[(&str, u8, Priority)] = &[
    ("is_environment_in_danger", 0, Priority::P0Critical),
    ("is_person_in_danger", 0, Priority::P0Critical),
    ("is_stimulus_authentic", 0, Priority::P0Critical),
    ("is_action_authorized", 0, Priority::P0Critical),
    ("is_person_known", 1, Priority::P1Foreground),
    ("is_audio_visual_consistent", 1, Priority::P1Foreground),
    ("is_person_trusted", 1, Priority::P1Foreground),
    ("has_prior_episodic_history", 1, Priority::P1Foreground),
    ("has_known_social_relations", 1, Priority::P1Foreground),
    ("is_person_distressed_or_tired", 2, Priority::P1Foreground),
    ("has_ambient_approach_signal", 2, Priority::P1Foreground),
    ("is_weather_attire_cue_active", 2, Priority::P2Background),
    ("is_person_carrying_items", 2, Priority::P2Background),
    ("has_appearance_changed", 2, Priority::P2Background),
    ("is_within_usual_schedule", 2, Priority::P2Background),
    ("is_expected_household_arrival", 2, Priority::P2Background),
    ("is_home_climate_aligned", 2, Priority::P2Background),
    ("is_co_presence_affinity_high", 2, Priority::P2Background),
    ("has_health_or_routine_reminder", 2, Priority::P2Background),
    ("is_night_unaccompanied_guest", 2, Priority::P2Background),
];

fn make_item(
    key: &str,
    ring: u8,
    priority: Priority,
    truth: TruthValue,
    confidence: f32,
    source: &str,
    detail: &str,
) -> InquiryItem {
    InquiryItem {
        key: key.to_string(),
        ring,
        priority,
        truth,
        confidence: confidence.clamp(0.0, 1.0),
        answer_source: source.to_string(),
        detail: detail.to_string(),
    }
}

fn evaluate_core_list(
    facts: &BTreeMap<String, TruthValue>,
    details: &BTreeMap<String, String>,
) -> Vec<InquiryItem> {
    let mut items = Vec::with_capacity(CORE_INQUIRIES.len());
    for &(key, ring, prio) in CORE_INQUIRIES {
        let truth = facts.get(key).copied().unwrap_or(TruthValue::Unknown);
        let conf = match truth {
            TruthValue::True | TruthValue::False => 0.92,
            TruthValue::Conflict => 0.85,
            TruthValue::Unknown => 0.15,
        };
        let src = if truth == TruthValue::Unknown {
            "unanswered"
        } else {
            "local_memory_or_sensor"
        };
        let det = details.get(key).cloned().unwrap_or_default();
        items.push(make_item(key, ring, prio, truth, conf, src, &det));
    }
    items
}

fn spawn_causal_inquiries(
    activations: &[ActivatedNode],
    facts: &BTreeMap<String, TruthValue>,
    existing_keys: &BTreeSet<String>,
) -> (Vec<InquiryItem>, Vec<String>) {
    let mut extra = Vec::new();
    let mut spawned = Vec::new();
    for act in activations.iter().take(24) {
        let key = format!("causal_check_{}", act.node);
        if existing_keys.contains(&key) {
            continue;
        }
        let truth = facts.get(&act.node).copied().unwrap_or(TruthValue::True);
        let prio = if act.node.contains("danger") || act.node.contains("threat") {
            Priority::P0Critical
        } else if act.hops <= 1 {
            Priority::P1Foreground
        } else {
            Priority::P2Background
        };
        spawned.push(key.clone());
        extra.push(make_item(
            &key,
            3,
            prio,
            truth,
            act.activation,
            "spreading_activation",
            &act.via.join("->"),
        ));
    }
    (extra, spawned)
}

#[must_use]
pub fn evaluate_cycle(
    graph: &CausalGraph,
    facts: &BTreeMap<String, TruthValue>,
    details: &BTreeMap<String, String>,
    novelty_score: f32,
) -> EvaluationReport {
    let mut inquiries = evaluate_core_list(facts, details);
    let existing_keys: BTreeSet<String> = inquiries.iter().map(|i| i.key.clone()).collect();
    let activations = graph.spread(facts);
    let (causal_items, spawned_background) =
        spawn_causal_inquiries(&activations, facts, &existing_keys);
    inquiries.extend(causal_items);
    inquiries.sort_by_key(|i| (i.priority, i.ring));

    let p0_danger = inquiries.iter().any(|i| {
        i.priority == Priority::P0Critical
            && ((i.key.contains("danger") || i.key.contains("threat"))
                && i.truth == TruthValue::True)
    });
    let conflict_count = inquiries
        .iter()
        .filter(|i| i.truth == TruthValue::Conflict)
        .count();
    let resolved_count = inquiries.iter().filter(|i| i.truth.is_resolved()).count();
    let unknown_count = inquiries
        .iter()
        .filter(|i| i.truth == TruthValue::Unknown)
        .count();
    let fg_unknown = inquiries
        .iter()
        .filter(|i| i.priority == Priority::P1Foreground && i.truth == TruthValue::Unknown)
        .count();

    let total = inquiries.len().max(1);
    #[allow(clippy::cast_precision_loss)]
    let unknown_ratio = (unknown_count as f32) / (total as f32);
    let conflict_boost = if conflict_count > 0 { 0.35 } else { 0.0 };
    let uncertainty =
        (0.45 * novelty_score.clamp(0.0, 1.0) + 0.35 * unknown_ratio + conflict_boost)
            .clamp(0.0, 1.0);

    let route = if p0_danger {
        RouteDecision::ImmediateSafety
    } else if conflict_count > 0 {
        RouteDecision::AskUserClarification
    } else if uncertainty >= 0.58 && (novelty_score >= 0.55 || fg_unknown >= 3) {
        RouteDecision::CallLlm
    } else if !activations.is_empty() || resolved_count >= 4 {
        RouteDecision::LocalReflex
    } else {
        RouteDecision::SilentBackground
    };

    EvaluationReport {
        route,
        uncertainty,
        saved_llm_call: route != RouteDecision::CallLlm,
        total_inquiries: inquiries.len(),
        resolved_count,
        conflict_count,
        unknown_count,
        inquiries,
        activations,
        spawned_background,
    }
}
