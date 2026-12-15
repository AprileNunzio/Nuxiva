use std::collections::BTreeMap;

use nuxiva_gesture_core::Handedness;
use serde::{Deserialize, Serialize};

use crate::fingers::HandKinematics;

/// High-level task context inferred from hand/finger posture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandTaskContext {
    PrecisionPinch,
    OpenPalmNavigation,
    FistHold,
    Pointing,
    BimanualManipulation,
    GeneralGesture,
}

/// Online performance statistics tracked per `(context, algorithm_id)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlgorithmMetrics {
    pub algorithm_id: String,
    pub successes: u32,
    pub corrections: u32,
    pub avg_latency_ms: f32,
}

impl AlgorithmMetrics {
    #[must_use]
    pub fn new(algorithm_id: impl Into<String>) -> Self {
        Self {
            algorithm_id: algorithm_id.into(),
            successes: 0,
            corrections: 0,
            avg_latency_ms: 5.0,
        }
    }

    /// Smoothed Bayesian success score with a gentle latency penalty.
    #[must_use]
    pub fn quality_score(&self) -> f32 {
        // Laplace smoothing (alpha=2, beta=1) gives new algorithms a fair starting prior.
        let s = f32::from(u16::try_from(self.successes).unwrap_or(u16::MAX)) + 2.0;
        let c = f32::from(u16::try_from(self.corrections).unwrap_or(u16::MAX)) + 1.0;
        let accuracy = s / (s + c);
        let latency_penalty = (self.avg_latency_ms / 200.0).clamp(0.0, 0.25);
        (accuracy - latency_penalty).clamp(0.0, 1.0)
    }
}

/// Feedback signal recorded after an algorithm handles a hand/finger frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlgorithmFeedback {
    pub context: HandTaskContext,
    pub algorithm_id: String,
    pub success: bool,
    pub latency_ms: f32,
}

/// Routing output telling Nuxiva which algorithm to apply to a specific hand and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutingDecision {
    pub handedness: Handedness,
    pub context: HandTaskContext,
    pub algorithm_id: String,
    pub score: f32,
    pub pinned_by_user: bool,
}

/// Context-aware, self-improving router that picks the best algorithm per hand/finger task.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct HandAlgoRouter {
    /// Candidate algorithms registered for each hand task context.
    candidates: BTreeMap<HandTaskContext, Vec<String>>,
    /// Explicit user overrides (e.g. chosen from port 8080) per `(handedness, context)`.
    pinned: BTreeMap<(String, HandTaskContext), String>,
    /// Learned performance metrics per `(context, algorithm_id)`.
    metrics: BTreeMap<(HandTaskContext, String), AlgorithmMetrics>,
    default_algorithm: String,
}

impl HandAlgoRouter {
    #[must_use]
    pub fn new(default_algorithm: impl Into<String>) -> Self {
        Self {
            candidates: BTreeMap::new(),
            pinned: BTreeMap::new(),
            metrics: BTreeMap::new(),
            default_algorithm: default_algorithm.into(),
        }
    }

    pub fn register_candidate(
        &mut self,
        context: HandTaskContext,
        algorithm_id: impl Into<String>,
    ) {
        let id = algorithm_id.into();
        let list = self.candidates.entry(context).or_default();
        if !list.contains(&id) {
            list.push(id.clone());
        }
        self.metrics
            .entry((context, id.clone()))
            .or_insert_with(|| AlgorithmMetrics::new(id));
    }

    /// Pin a specific algorithm for a hand & context (user preference from port 8080).
    pub fn pin_algorithm(
        &mut self,
        handedness: Handedness,
        context: HandTaskContext,
        algorithm_id: impl Into<String>,
    ) {
        self.pinned
            .insert((hand_key(handedness), context), algorithm_id.into());
    }

    pub fn clear_pin(&mut self, handedness: Handedness, context: HandTaskContext) {
        self.pinned.remove(&(hand_key(handedness), context));
    }

    /// Infer the active task context from single-hand kinematics and total visible hands.
    #[must_use]
    pub fn infer_context(kin: &HandKinematics, visible_hands: usize) -> HandTaskContext {
        if visible_hands >= 2 && (kin.is_pinching || kin.is_open_palm) {
            return HandTaskContext::BimanualManipulation;
        }
        if kin.is_pinching {
            return HandTaskContext::PrecisionPinch;
        }
        if kin.is_open_palm {
            return HandTaskContext::OpenPalmNavigation;
        }
        if kin.is_fist {
            return HandTaskContext::FistHold;
        }
        if kin.extended_count == 1 && kin.finger(crate::fingers::Finger::Index).extended {
            return HandTaskContext::Pointing;
        }
        HandTaskContext::GeneralGesture
    }

    /// Choose which algorithm to apply for this hand, honoring user pins first and
    /// otherwise selecting the highest-scoring algorithm learned online.
    #[must_use]
    pub fn route(&self, kin: &HandKinematics, visible_hands: usize) -> RoutingDecision {
        let context = Self::infer_context(kin, visible_hands);
        if let Some(pinned_id) = self.pinned.get(&(hand_key(kin.handedness), context)) {
            let score = self
                .metrics
                .get(&(context, pinned_id.clone()))
                .map_or(1.0, AlgorithmMetrics::quality_score);
            return RoutingDecision {
                handedness: kin.handedness,
                context,
                algorithm_id: pinned_id.clone(),
                score,
                pinned_by_user: true,
            };
        }

        let mut best_id = self.default_algorithm.clone();
        let mut best_score = self
            .metrics
            .get(&(context, best_id.clone()))
            .map_or(0.5, AlgorithmMetrics::quality_score);

        if let Some(list) = self.candidates.get(&context) {
            for algo_id in list {
                let score = self
                    .metrics
                    .get(&(context, algo_id.clone()))
                    .map_or(0.5, AlgorithmMetrics::quality_score);
                if score > best_score {
                    best_score = score;
                    best_id.clone_from(algo_id);
                }
            }
        }

        RoutingDecision {
            handedness: kin.handedness,
            context,
            algorithm_id: best_id,
            score: best_score,
            pinned_by_user: false,
        }
    }

    /// Record real-world outcome so Nuxiva learns which algorithm performs best for each task.
    pub fn record_feedback(&mut self, feedback: &AlgorithmFeedback) {
        let entry = self
            .metrics
            .entry((feedback.context, feedback.algorithm_id.clone()))
            .or_insert_with(|| AlgorithmMetrics::new(feedback.algorithm_id.clone()));
        if feedback.success {
            entry.successes = entry.successes.saturating_add(1);
        } else {
            entry.corrections = entry.corrections.saturating_add(1);
        }
        let clamped_ms = feedback.latency_ms.clamp(0.0, 1000.0);
        entry.avg_latency_ms = 0.8 * entry.avg_latency_ms + 0.2 * clamped_ms;
    }

    #[must_use]
    pub fn metrics_for(
        &self,
        context: HandTaskContext,
        algorithm_id: &str,
    ) -> Option<&AlgorithmMetrics> {
        self.metrics.get(&(context, algorithm_id.to_owned()))
    }
}

fn hand_key(handedness: Handedness) -> String {
    match handedness {
        Handedness::Left => "left".to_owned(),
        Handedness::Right => "right".to_owned(),
        Handedness::Unknown => "unknown".to_owned(),
    }
}
