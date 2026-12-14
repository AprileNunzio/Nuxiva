use std::collections::{BTreeMap, BTreeSet};

use crate::logic::TruthValue;

pub const MAX_PROPAGATION_HOPS: u8 = 4;
pub const ACTIVATION_THRESHOLD: f32 = 0.32;
pub const DECAY_PER_HOP: f32 = 0.82;

#[derive(Debug, Clone, PartialEq)]
pub struct CausalEdge {
    pub source: String,
    pub target: String,
    pub weight: f32,
    pub confirmations: u32,
    pub rejections: u32,
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivatedNode {
    pub node: String,
    pub activation: f32,
    pub hops: u8,
    pub via: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CausalGraph {
    edges: BTreeMap<(String, String), CausalEdge>,
}

impl CausalGraph {
    #[must_use]
    pub fn with_core_priors() -> Self {
        let mut g = Self::default();
        let priors: &[(&str, &str, f32)] = &[
            ("heavy_coat", "cold_outside", 0.82),
            ("umbrella_wet", "rain_outside", 0.88),
            ("cold_outside", "check_home_heating", 0.76),
            ("cold_outside", "offer_warm_drink", 0.62),
            ("rain_outside", "check_windows_closed", 0.80),
            ("car_approaching", "possible_household_arrival", 0.74),
            ("possible_household_arrival", "prewarm_entry_camera", 0.85),
            ("possible_household_arrival", "check_expected_commute", 0.80),
            ("doorbell_ring", "visitor_at_entrance", 0.92),
            ("visitor_at_entrance", "prewarm_entry_camera", 0.90),
            ("glass_break", "security_threat", 0.95),
            ("smoke_alarm", "environment_danger", 0.98),
            ("person_fall", "person_danger", 0.97),
            ("vital_anomaly", "person_danger", 0.90),
            ("unknown_person_night", "security_threat", 0.84),
            ("person_tired", "lower_light_intensity", 0.64),
            ("person_stressed", "calm_response_tone", 0.78),
            ("carrying_groceries", "unlock_kitchen_assist", 0.68),
            ("carrying_luggage", "departure_or_return", 0.76),
            ("identity_conflict", "block_profile_write", 0.99),
            ("identity_conflict", "request_disambiguation", 0.88),
            ("spoof_detected", "security_threat", 0.94),
            ("cough_detected", "check_person_wellbeing", 0.65),
            ("crying_detected", "check_person_wellbeing", 0.86),
            ("siren_detected", "environment_danger", 0.88),
            ("gunshot_or_bang", "security_threat", 0.96),
            ("footsteps_night", "elevate_sentinel_watch", 0.79),
        ];
        for &(src, dst, w) in priors {
            g.upsert_edge(src, dst, w, "prior");
        }
        g
    }

    pub fn upsert_edge(&mut self, source: &str, target: &str, weight: f32, origin: &str) {
        let s = source.trim().to_ascii_lowercase();
        let t = target.trim().to_ascii_lowercase();
        if s.is_empty() || t.is_empty() || s == t || !weight.is_finite() {
            return;
        }
        let clamped = weight.clamp(0.05, 0.99);
        let entry = self
            .edges
            .entry((s.clone(), t.clone()))
            .or_insert_with(|| CausalEdge {
                source: s,
                target: t,
                weight: clamped,
                confirmations: 1,
                rejections: 0,
                origin: origin.trim().to_ascii_lowercase(),
            });
        entry.weight = clamped;
    }

    pub fn reinforce(&mut self, source: &str, target: &str, positive: bool) -> Option<f32> {
        let key = (
            source.trim().to_ascii_lowercase(),
            target.trim().to_ascii_lowercase(),
        );
        let edge = self.edges.get_mut(&key)?;
        if positive {
            edge.confirmations = edge.confirmations.saturating_add(1);
            edge.weight = (edge.weight + 0.06).clamp(0.05, 0.99);
        } else {
            edge.rejections = edge.rejections.saturating_add(1);
            edge.weight = (edge.weight - 0.14).clamp(0.0, 0.99);
        }
        let w = edge.weight;
        if w < 0.12 && edge.origin != "prior" {
            self.edges.remove(&key);
        }
        Some(w)
    }

    pub fn remove_edge(&mut self, source: &str, target: &str) -> bool {
        let key = (
            source.trim().to_ascii_lowercase(),
            target.trim().to_ascii_lowercase(),
        );
        self.edges.remove(&key).is_some()
    }

    #[must_use]
    pub fn edges(&self) -> Vec<CausalEdge> {
        self.edges.values().cloned().collect()
    }

    #[must_use]
    pub fn spread(&self, seeds: &BTreeMap<String, TruthValue>) -> Vec<ActivatedNode> {
        let mut scores: BTreeMap<String, (f32, u8, Vec<String>)> = BTreeMap::new();
        let mut frontier: Vec<(String, f32, u8, Vec<String>)> = Vec::new();
        let mut blocked: BTreeSet<String> = BTreeSet::new();

        for (node, tv) in seeds {
            let clean = node.trim().to_ascii_lowercase();
            match tv {
                TruthValue::True => {
                    scores.insert(clean.clone(), (1.0, 0, vec![clean.clone()]));
                    frontier.push((clean.clone(), 1.0, 0, vec![clean]));
                }
                TruthValue::False => {
                    blocked.insert(clean);
                }
                TruthValue::Conflict => {
                    scores.insert(clean.clone(), (0.9, 0, vec![clean.clone()]));
                    frontier.push((clean.clone(), 0.9, 0, vec![clean]));
                }
                TruthValue::Unknown => {}
            }
        }

        let mut hop = 0_u8;
        while hop < MAX_PROPAGATION_HOPS && !frontier.is_empty() {
            let mut next_frontier = Vec::new();
            for (src, act, depth, path) in frontier {
                for edge in self.edges.values().filter(|e| e.source == src) {
                    if blocked.contains(&edge.target) || path.contains(&edge.target) {
                        continue;
                    }
                    let propagated = act * edge.weight * DECAY_PER_HOP;
                    if propagated < ACTIVATION_THRESHOLD {
                        continue;
                    }
                    let next_depth = depth.saturating_add(1);
                    let replace = scores
                        .get(&edge.target)
                        .is_none_or(|(prev, _, _)| propagated > *prev + 0.01);
                    if replace {
                        let mut next_path = path.clone();
                        next_path.push(edge.target.clone());
                        scores.insert(
                            edge.target.clone(),
                            (propagated, next_depth, next_path.clone()),
                        );
                        next_frontier.push((
                            edge.target.clone(),
                            propagated,
                            next_depth,
                            next_path,
                        ));
                    }
                }
            }
            frontier = next_frontier;
            hop = hop.saturating_add(1);
        }

        let mut out: Vec<ActivatedNode> = scores
            .into_iter()
            .filter(|(_, (_, d, _))| *d > 0)
            .map(|(node, (activation, hops, via))| ActivatedNode {
                node,
                activation,
                hops,
                via,
            })
            .collect();
        out.sort_by(|a, b| b.activation.total_cmp(&a.activation));
        out
    }
}
