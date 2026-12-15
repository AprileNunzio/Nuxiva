use std::collections::BTreeMap;

use nuxiva_gesture_core::{Hand, Handedness, Joint};
use serde::{Deserialize, Serialize};

use crate::fingers::{Finger, analyze_hand};

/// Fixed number of normalized temporal steps per learned movement prototype.
pub const RESAMPLE_LEN: usize = 16;

/// Compact, translation- and scale-invariant 3D feature vector for a single hand frame.
/// Stores normalized 3D coordinates of all 5 fingertips relative to wrist (`15` floats)
/// plus the 5 finger extension ratios (`5` floats) = 20 floats total.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KinematicStep {
    pub features: [f32; 20],
}

impl KinematicStep {
    #[must_use]
    pub fn from_hand(hand: &Hand) -> Self {
        let kin = analyze_hand(hand);
        let wrist = hand.at(Joint::Wrist);
        let scale = kin.palm_scale.max(1e-4);
        let mut features = [0.0_f32; 20];

        for (idx, finger) in Finger::ALL.iter().enumerate() {
            let state = kin.finger(*finger);
            let base = idx.saturating_mul(3);
            if let Some(slot) = features.get_mut(base) {
                *slot = (state.tip.x - wrist.x) / scale;
            }
            if let Some(slot) = features.get_mut(base.saturating_add(1)) {
                *slot = (state.tip.y - wrist.y) / scale;
            }
            if let Some(slot) = features.get_mut(base.saturating_add(2)) {
                *slot = (state.tip.z - wrist.z) / scale;
            }
            if let Some(slot) = features.get_mut(15_usize.saturating_add(idx)) {
                *slot = state.extension;
            }
        }
        Self { features }
    }

    #[must_use]
    pub fn distance(&self, other: &Self) -> f32 {
        let mut acc = 0.0_f32;
        for (a, b) in self.features.iter().zip(other.features.iter()) {
            let d = *a - *b;
            acc += d * d;
        }
        acc.sqrt()
    }

    #[must_use]
    pub fn blend(&self, other: &Self, alpha: f32) -> Self {
        let w = alpha.clamp(0.0, 1.0);
        let inv = 1.0 - w;
        let mut features = [0.0_f32; 20];
        for ((dst, a), b) in features
            .iter_mut()
            .zip(self.features.iter())
            .zip(other.features.iter())
        {
            *dst = inv * *a + w * *b;
        }
        Self { features }
    }
}

/// Learned 3D movement prototype that improves online from user demonstrations and feedback.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MovementPrototype {
    pub id: String,
    pub label: String,
    pub handedness: Handedness,
    pub steps: Vec<KinematicStep>,
    pub demonstrations: u32,
    pub confirmations: u32,
    pub rejections: u32,
    /// Maximum average DTW step distance considered a valid match (adapts online).
    pub max_distance: f32,
}

/// Result of recognizing a live hand trajectory against learned prototypes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MovementMatch {
    pub movement_id: String,
    pub label: String,
    pub dtw_distance: f32,
    pub confidence: f32,
}

/// Deterministic episode export compatible with `LeRobot` / Copper replay pipelines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DemonstrationExport {
    pub movement_id: String,
    pub label: String,
    pub handedness: Handedness,
    pub sample_count: usize,
    pub steps: Vec<KinematicStep>,
}

fn idx_to_f32(v: usize) -> f32 {
    f32::from(u16::try_from(v).unwrap_or(u16::MAX))
}

/// Resample an arbitrary-length sequence of steps into `target_len` evenly spaced steps.
#[must_use]
pub fn resample_steps(raw: &[KinematicStep], target_len: usize) -> Vec<KinematicStep> {
    if raw.is_empty() || target_len == 0 {
        return Vec::new();
    }
    if raw.len() == 1 || target_len == 1 {
        return raw.first().cloned().into_iter().collect();
    }

    let last_src = raw.len().saturating_sub(1);
    let last_dst = target_len.saturating_sub(1);
    let mut out = Vec::with_capacity(target_len);

    for i in 0..target_len {
        let pos = idx_to_f32(i) * idx_to_f32(last_src) / idx_to_f32(last_dst);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let lo = (pos.floor() as usize).min(last_src);
        let hi = lo.saturating_add(1).min(last_src);
        let frac = pos - idx_to_f32(lo);

        if let (Some(a), Some(b)) = (raw.get(lo), raw.get(hi)) {
            out.push(a.blend(b, frac));
        }
    }
    out
}

/// Pure safe Rust Dynamic Time Warping (DTW) normalized per step.
#[must_use]
pub fn dtw_distance(seq_a: &[KinematicStep], seq_b: &[KinematicStep]) -> f32 {
    let n = seq_a.len();
    let m = seq_b.len();
    if n == 0 || m == 0 {
        return f32::INFINITY;
    }

    let cols = m.saturating_add(1);
    let mut prev = vec![f32::INFINITY; cols];
    let mut curr = vec![f32::INFINITY; cols];
    if let Some(first) = prev.get_mut(0) {
        *first = 0.0;
    }

    for (i, step_a) in seq_a.iter().enumerate() {
        if let Some(c0) = curr.get_mut(0) {
            *c0 = f32::INFINITY;
        }
        for (j, step_b) in seq_b.iter().enumerate() {
            let cost = step_a.distance(step_b);
            let j1 = j.saturating_add(1);
            let up = prev.get(j1).copied().unwrap_or(f32::INFINITY);
            let left = curr.get(j).copied().unwrap_or(f32::INFINITY);
            let diag = prev.get(j).copied().unwrap_or(f32::INFINITY);
            if let Some(cell) = curr.get_mut(j1) {
                *cell = cost + up.min(left).min(diag);
            }
        }
        core::mem::swap(&mut prev, &mut curr);
        let _ = i;
    }

    let total = prev.get(m).copied().unwrap_or(f32::INFINITY);
    let norm = idx_to_f32(n.max(m));
    total / norm.max(1.0)
}

/// Few-shot hand & finger movement learner with online self-improvement.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct MovementLearner {
    prototypes: BTreeMap<String, MovementPrototype>,
}

impl MovementLearner {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn prototypes(&self) -> &BTreeMap<String, MovementPrototype> {
        &self.prototypes
    }

    /// Learn a new movement or refine an existing prototype from a human hand demonstration.
    pub fn learn_demonstration(
        &mut self,
        id: &str,
        label: &str,
        frames: &[Hand],
    ) -> Option<&MovementPrototype> {
        if id.trim().is_empty() || frames.is_empty() {
            return None;
        }
        let raw: Vec<KinematicStep> = frames.iter().map(KinematicStep::from_hand).collect();
        let resampled = resample_steps(&raw, RESAMPLE_LEN);
        let handedness = frames.first().map_or(Handedness::Unknown, |h| h.handedness);

        let entry = self
            .prototypes
            .entry(id.to_owned())
            .and_modify(|proto| {
                let count = proto.demonstrations.saturating_add(1);
                let alpha = (1.0 / f32::from(u16::try_from(count).unwrap_or(20))).clamp(0.1, 0.5);
                for (dst, src) in proto.steps.iter_mut().zip(resampled.iter()) {
                    *dst = dst.blend(src, alpha);
                }
                proto.demonstrations = count;
            })
            .or_insert_with(|| MovementPrototype {
                id: id.to_owned(),
                label: label.to_owned(),
                handedness,
                steps: resampled,
                demonstrations: 1,
                confirmations: 0,
                rejections: 0,
                max_distance: 2.2,
            });

        Some(entry)
    }

    /// Recognize the closest learned movement from a live hand sequence using DTW.
    #[must_use]
    pub fn recognize(&self, frames: &[Hand]) -> Option<MovementMatch> {
        if frames.is_empty() || self.prototypes.is_empty() {
            return None;
        }
        let raw: Vec<KinematicStep> = frames.iter().map(KinematicStep::from_hand).collect();
        let query = resample_steps(&raw, RESAMPLE_LEN);
        let query_hand = frames.first().map_or(Handedness::Unknown, |h| h.handedness);

        let mut best: Option<MovementMatch> = None;
        for proto in self.prototypes.values() {
            if proto.handedness != Handedness::Unknown
                && query_hand != Handedness::Unknown
                && proto.handedness != query_hand
            {
                continue;
            }
            let dist = dtw_distance(&query, &proto.steps);
            if dist > proto.max_distance {
                continue;
            }
            let confidence = (1.0 - (dist / proto.max_distance.max(1e-4))).clamp(0.0, 1.0);
            let is_better = best
                .as_ref()
                .is_none_or(|current| dist < current.dtw_distance);
            if is_better {
                best = Some(MovementMatch {
                    movement_id: proto.id.clone(),
                    label: proto.label.clone(),
                    dtw_distance: dist,
                    confidence,
                });
            }
        }
        best
    }

    /// Online self-improvement: confirmed matches gently refine the prototype;
    /// false positives tighten `max_distance` so Nuxiva becomes more accurate over time.
    pub fn record_feedback(&mut self, movement_id: &str, frames: &[Hand], confirmed: bool) -> bool {
        let Some(proto) = self.prototypes.get_mut(movement_id) else {
            return false;
        };
        if confirmed {
            proto.confirmations = proto.confirmations.saturating_add(1);
            if !frames.is_empty() {
                let raw: Vec<KinematicStep> = frames.iter().map(KinematicStep::from_hand).collect();
                let resampled = resample_steps(&raw, RESAMPLE_LEN);
                for (dst, src) in proto.steps.iter_mut().zip(resampled.iter()) {
                    *dst = dst.blend(src, 0.15);
                }
            }
        } else {
            proto.rejections = proto.rejections.saturating_add(1);
            proto.max_distance = (proto.max_distance * 0.90).max(0.35);
        }
        true
    }

    /// Export a learned movement for deterministic replay or `LeRobot` dataset training.
    #[must_use]
    pub fn export_demonstration(&self, movement_id: &str) -> Option<DemonstrationExport> {
        let proto = self.prototypes.get(movement_id)?;
        Some(DemonstrationExport {
            movement_id: proto.id.clone(),
            label: proto.label.clone(),
            handedness: proto.handedness,
            sample_count: proto.steps.len(),
            steps: proto.steps.clone(),
        })
    }
}
