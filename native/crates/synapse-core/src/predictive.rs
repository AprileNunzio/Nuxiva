use std::collections::BTreeMap;

use crate::graph::CausalGraph;
use crate::inquiry::{EvaluationReport, RouteDecision, evaluate_cycle};
use crate::logic::TruthValue;

pub const DEFAULT_DEBOUNCE_WINDOW_SECS: f64 = 1.5;
pub const DEFAULT_MIN_HITS: usize = 2;
pub const P0_IMMEDIATE_CONFIDENCE: f32 = 0.92;

#[derive(Debug, Clone, Default)]
pub struct WorldStateTracker {
    expected: BTreeMap<String, TruthValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeltaResult {
    pub changed_facts: BTreeMap<String, TruthValue>,
    pub prediction_error: f32,
    pub unchanged_count: usize,
}

impl WorldStateTracker {
    pub fn compute_delta(&mut self, observed: &BTreeMap<String, TruthValue>) -> DeltaResult {
        let mut changed = BTreeMap::new();
        let mut unchanged = 0_usize;
        for (k, &v) in observed {
            let prev = self.expected.get(k).copied().unwrap_or(TruthValue::Unknown);
            if prev == v {
                unchanged = unchanged.saturating_add(1);
            } else {
                changed.insert(k.clone(), v);
                self.expected.insert(k.clone(), v);
            }
        }
        let total = observed.len().max(1);
        #[allow(clippy::cast_precision_loss)]
        let error = (changed.len() as f32) / (total as f32);
        DeltaResult {
            changed_facts: changed,
            prediction_error: error.clamp(0.0, 1.0),
            unchanged_count: unchanged,
        }
    }

    pub fn reset(&mut self) {
        self.expected.clear();
    }
}

#[derive(Debug, Clone)]
struct WindowSample {
    at: f64,
    confidence: f32,
}

#[derive(Debug, Clone)]
pub struct TemporalDebouncer {
    window_secs: f64,
    min_hits: usize,
    buckets: BTreeMap<String, Vec<WindowSample>>,
}

impl Default for TemporalDebouncer {
    fn default() -> Self {
        Self::new(DEFAULT_DEBOUNCE_WINDOW_SECS, DEFAULT_MIN_HITS)
    }
}

impl TemporalDebouncer {
    #[must_use]
    pub const fn new(window_secs: f64, min_hits: usize) -> Self {
        Self {
            window_secs,
            min_hits,
            buckets: BTreeMap::new(),
        }
    }

    pub fn observe(
        &mut self,
        key: &str,
        confidence: f32,
        now: f64,
        is_p0_critical: bool,
    ) -> TruthValue {
        let clean = key.trim().to_ascii_lowercase();
        if clean.is_empty() || !confidence.is_finite() || confidence <= 0.0 {
            return TruthValue::Unknown;
        }
        if is_p0_critical && confidence >= P0_IMMEDIATE_CONFIDENCE {
            return TruthValue::True;
        }
        let cutoff = now - self.window_secs;
        let bucket = self.buckets.entry(clean).or_default();
        bucket.retain(|s| s.at >= cutoff);
        bucket.push(WindowSample {
            at: now,
            confidence: confidence.clamp(0.0, 1.0),
        });
        if bucket.len() < self.min_hits {
            return TruthValue::Unknown;
        }
        let sum: f32 = bucket.iter().map(|s| s.confidence).sum();
        #[allow(clippy::cast_precision_loss)]
        let avg = sum / (bucket.len() as f32);
        if avg >= 0.55 {
            TruthValue::True
        } else {
            TruthValue::Unknown
        }
    }
}

#[must_use]
pub fn is_cue_suppressed_by_activity(cue: &str, activity: &str) -> bool {
    let c = cue.trim().to_ascii_lowercase();
    let a = activity.trim().to_ascii_lowercase();
    if a.is_empty() || a == "idle" || a == "unknown" {
        return false;
    }
    matches!(
        (c.as_str(), a.as_str()),
        (
            "heavy_coat" | "umbrella_wet",
            "organizing_wardrobe" | "cleaning" | "laundry"
        ) | ("person_tired", "exercising" | "sleeping")
            | ("cough_detected", "cooking_spices")
            | ("carrying_luggage", "organizing_wardrobe" | "cleaning")
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct PredictiveReport {
    pub prediction_error: f32,
    pub skipped_unchanged: bool,
    pub suppressed_cues: Vec<String>,
    pub evaluation: EvaluationReport,
}

#[must_use]
pub fn evaluate_predictive_cycle(
    graph: &CausalGraph,
    tracker: &mut WorldStateTracker,
    observed_facts: &BTreeMap<String, TruthValue>,
    details: &BTreeMap<String, String>,
    current_activity: &str,
    novelty_score: f32,
) -> PredictiveReport {
    let mut filtered = BTreeMap::new();
    let mut suppressed = Vec::new();
    for (k, &v) in observed_facts {
        if v == TruthValue::True && is_cue_suppressed_by_activity(k, current_activity) {
            suppressed.push(k.clone());
            filtered.insert(k.clone(), TruthValue::False);
        } else {
            filtered.insert(k.clone(), v);
        }
    }

    let delta = tracker.compute_delta(&filtered);
    let has_danger = filtered.iter().any(|(k, &v)| {
        v == TruthValue::True
            && (k.contains("danger") || k.contains("alarm") || k.contains("gunshot"))
    });
    if delta.changed_facts.is_empty() && !has_danger && novelty_score < 0.55 {
        let eval = EvaluationReport {
            route: RouteDecision::SilentBackground,
            uncertainty: 0.0,
            saved_llm_call: true,
            total_inquiries: 0,
            resolved_count: delta.unchanged_count,
            conflict_count: 0,
            unknown_count: 0,
            inquiries: Vec::new(),
            activations: Vec::new(),
            spawned_background: Vec::new(),
        };
        return PredictiveReport {
            prediction_error: 0.0,
            skipped_unchanged: true,
            suppressed_cues: suppressed,
            evaluation: eval,
        };
    }

    let eval = evaluate_cycle(graph, &filtered, details, novelty_score);
    PredictiveReport {
        prediction_error: delta.prediction_error,
        skipped_unchanged: false,
        suppressed_cues: suppressed,
        evaluation: eval,
    }
}
