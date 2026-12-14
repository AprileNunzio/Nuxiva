use std::collections::HashMap;

use crate::idiolect_phonetics::phonetic_norm;
use crate::isolator_dsp::rms_f32;
use crate::speaker::valid_slug;

const MAX_DRIFT_ROOMS: usize = 32;
const DRIFT_ALERT_DB: f32 = 6.0;
const MIN_ENROLL_SNR_DB: f32 = 8.0;
const MAX_ENROLL_CLIP_RATIO: f32 = 0.02;
const MIN_WORD_SIMILARITY: f32 = 0.72;

#[derive(Debug, Clone, PartialEq)]
pub struct AttributionFusionInput {
    pub primary_score: f32,
    pub secondary_score: Option<f32>,
    pub prosody_match: f32,
    pub doa_match: Option<f32>,
    pub visual_present: Option<bool>,
    pub is_media: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttributionFusionResult {
    pub confidence: f32,
    pub tier: &'static str,
    pub dual_agreed: bool,
}

#[must_use]
pub fn fuse_attribution(input: &AttributionFusionInput) -> AttributionFusionResult {
    let p1 = clamp01(input.primary_score);
    let prosody = clamp01(input.prosody_match);
    let (bio, dual_agreed) = match input.secondary_score {
        Some(raw) => {
            let p2 = clamp01(raw);
            let agreed = p1 >= 0.58 && p2 >= 0.58 && (p1 - p2).abs() <= 0.22;
            (0.55 * p1 + 0.45 * p2, agreed)
        }
        None => (p1, p1 >= 0.74),
    };
    let mut score = 0.80 * bio + 0.10 * prosody;
    if let Some(doa) = input.doa_match {
        score += 0.05 * clamp01(doa);
    } else {
        score += 0.05 * bio;
    }
    match input.visual_present {
        Some(true) => score += 0.05,
        Some(false) => score -= 0.08,
        None => score += 0.05 * bio,
    }
    if input.is_media {
        score -= 0.25;
    }
    let confidence = score.clamp(0.0, 1.0);
    let tier = if input.is_media && confidence < 0.72 {
        "media"
    } else if confidence >= 0.72 && dual_agreed {
        "verified"
    } else if confidence >= 0.55 {
        "probable"
    } else {
        "guest"
    };
    AttributionFusionResult {
        confidence,
        tier,
        dual_agreed,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnrollmentScore {
    pub passed: bool,
    pub similarity: f32,
    pub snr_db: f32,
    pub clip_ratio: f32,
    pub reason: &'static str,
    pub learned_pairs: Vec<(String, String)>,
}

#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn score_enrollment_step(
    expected: &str,
    heard: &str,
    samples: &[f32],
    noise_floor: f32,
) -> EnrollmentScore {
    let rms = rms_f32(samples);
    let floor = if noise_floor.is_finite() {
        noise_floor.max(1e-5)
    } else {
        1e-4
    };
    let snr_db = 20.0 * (rms.max(1e-6) / floor).log10();
    let clipped = samples.iter().filter(|s| s.abs() >= 0.985).count();
    let clip_ratio = if samples.is_empty() {
        0.0
    } else {
        clipped as f32 / samples.len() as f32
    };
    if samples.len() < 3_200 || rms < 0.002 {
        return EnrollmentScore {
            passed: false,
            similarity: 0.0,
            snr_db,
            clip_ratio,
            reason: "too_quiet",
            learned_pairs: Vec::new(),
        };
    }
    if clip_ratio > MAX_ENROLL_CLIP_RATIO {
        return EnrollmentScore {
            passed: false,
            similarity: 0.0,
            snr_db,
            clip_ratio,
            reason: "clipping",
            learned_pairs: Vec::new(),
        };
    }
    if snr_db < MIN_ENROLL_SNR_DB {
        return EnrollmentScore {
            passed: false,
            similarity: 0.0,
            snr_db,
            clip_ratio,
            reason: "too_noisy",
            learned_pairs: Vec::new(),
        };
    }
    let exp_norm = phonetic_norm(expected);
    let hrd_norm = phonetic_norm(heard);
    if exp_norm.is_empty() || hrd_norm.is_empty() {
        return EnrollmentScore {
            passed: false,
            similarity: 0.0,
            snr_db,
            clip_ratio,
            reason: "no_speech",
            learned_pairs: Vec::new(),
        };
    }
    let sim = normalized_similarity(&exp_norm, &hrd_norm);
    let mut pairs = Vec::new();
    let exp_words: Vec<&str> = expected.split_whitespace().collect();
    let hrd_words: Vec<&str> = heard.split_whitespace().collect();
    if exp_words.len() == hrd_words.len() {
        for (e, h) in exp_words.iter().zip(&hrd_words) {
            if !e.eq_ignore_ascii_case(h) && phonetic_norm(e) != phonetic_norm(h) {
                pairs.push(((*h).to_string(), (*e).to_string()));
            }
        }
    }
    let passed = sim >= MIN_WORD_SIMILARITY;
    EnrollmentScore {
        passed,
        similarity: sim,
        snr_db,
        clip_ratio,
        reason: if passed { "ok" } else { "mismatch" },
        learned_pairs: pairs,
    }
}

#[allow(clippy::cast_precision_loss)]
fn normalized_similarity(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let max_len = ac.len().max(bc.len());
    if max_len == 0 {
        return 1.0;
    }
    let mut prev: Vec<usize> = (0..=bc.len()).collect();
    let mut curr = vec![0_usize; bc.len().saturating_add(1)];
    for (i, ca) in ac.iter().enumerate() {
        if let Some(first) = curr.first_mut() {
            *first = i.saturating_add(1);
        }
        for (j, cb) in bc.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let del = prev
                .get(j.saturating_add(1))
                .copied()
                .unwrap_or(max_len)
                .saturating_add(1);
            let ins = curr.get(j).copied().unwrap_or(max_len).saturating_add(1);
            let sub = prev.get(j).copied().unwrap_or(max_len).saturating_add(cost);
            if let Some(slot) = curr.get_mut(j.saturating_add(1)) {
                *slot = del.min(ins).min(sub);
            }
        }
        prev.clone_from(&curr);
    }
    let dist = prev.get(bc.len()).copied().unwrap_or(max_len);
    (1.0 - dist as f32 / max_len as f32).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrdtIdiolectRow {
    pub slug: String,
    pub spoken: String,
    pub canonical: String,
    pub confirmations: u32,
    pub rejections: u32,
    pub approved: bool,
    pub updated_at: f64,
}

#[must_use]
pub fn merge_crdt_rows(
    local: &[CrdtIdiolectRow],
    remote: &[CrdtIdiolectRow],
) -> Vec<CrdtIdiolectRow> {
    let mut merged: HashMap<(String, String, String), CrdtIdiolectRow> = HashMap::new();
    for row in local.iter().chain(remote.iter()) {
        if !valid_slug(&row.slug) || row.slug.starts_with("guest-") {
            continue;
        }
        let key = (
            row.slug.clone(),
            phonetic_norm(&row.spoken),
            row.canonical.to_ascii_lowercase(),
        );
        if key.1.is_empty() {
            continue;
        }
        merged
            .entry(key)
            .and_modify(|cur| {
                cur.confirmations = cur.confirmations.max(row.confirmations);
                cur.rejections = cur.rejections.max(row.rejections);
                cur.approved = cur.approved || row.approved;
                if row.updated_at > cur.updated_at {
                    cur.updated_at = row.updated_at;
                    cur.spoken.clone_from(&row.spoken);
                    cur.canonical.clone_from(&row.canonical);
                }
            })
            .or_insert_with(|| row.clone());
    }
    let mut out: Vec<CrdtIdiolectRow> = merged.into_values().collect();
    out.sort_by(|a, b| a.slug.cmp(&b.slug).then_with(|| a.spoken.cmp(&b.spoken)));
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomMetrics {
    pub room: String,
    pub baseline_snr_db: f32,
    pub current_snr_db: f32,
    pub agreement_avg: f32,
    pub guard_triggers: u32,
    pub utterances: u32,
    pub drift_alert: bool,
}

#[derive(Debug, Default)]
pub struct MicTelemetry {
    rooms: HashMap<String, RoomMetrics>,
}

impl MicTelemetry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(
        &mut self,
        room: &str,
        snr_db: f32,
        agreement: Option<f32>,
        guard_triggered: bool,
    ) -> bool {
        let clean_room = room.trim().to_ascii_lowercase();
        if clean_room.is_empty() || clean_room.len() > 32 || !snr_db.is_finite() {
            return false;
        }
        if !self.rooms.contains_key(&clean_room) && self.rooms.len() >= MAX_DRIFT_ROOMS {
            return false;
        }
        let clamped_snr = snr_db.clamp(-10.0, 60.0);
        let entry = self
            .rooms
            .entry(clean_room.clone())
            .or_insert_with(|| RoomMetrics {
                room: clean_room,
                baseline_snr_db: clamped_snr,
                current_snr_db: clamped_snr,
                agreement_avg: 1.0,
                guard_triggers: 0,
                utterances: 0,
                drift_alert: false,
            });
        entry.utterances = entry.utterances.saturating_add(1);
        if entry.utterances <= 10 {
            entry.baseline_snr_db = entry.baseline_snr_db * 0.8 + clamped_snr * 0.2;
        }
        entry.current_snr_db = entry.current_snr_db * 0.85 + clamped_snr * 0.15;
        if let Some(agr) = agreement {
            if agr.is_finite() {
                entry.agreement_avg = entry.agreement_avg * 0.85 + agr.clamp(0.0, 1.0) * 0.15;
            }
        }
        if guard_triggered {
            entry.guard_triggers = entry.guard_triggers.saturating_add(1);
        }
        entry.drift_alert = entry.utterances >= 6
            && (entry.baseline_snr_db - entry.current_snr_db) >= DRIFT_ALERT_DB;
        entry.drift_alert
    }

    #[must_use]
    pub fn snapshot(&self) -> Vec<RoomMetrics> {
        let mut list: Vec<RoomMetrics> = self.rooms.values().cloned().collect();
        list.sort_by(|a, b| a.room.cmp(&b.room));
        list
    }
}

fn clamp01(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
