pub const PRESENTER_EXCLUDE_THRESHOLD: f32 = 0.52;
pub const MIN_SNR_DB: f32 = 12.0;
pub const MAX_CLIP_RATIO: f32 = 0.015;
pub const MIN_DURATION_SECS: f32 = 1.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateReason {
    Accepted,
    PresenterVoiceDetected,
    OverlapDetected,
    TooShort,
    TooNoisy,
    Clipping,
    TargetNotFacing,
}

impl GateReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::PresenterVoiceDetected => "presenter_voice_detected",
            Self::OverlapDetected => "overlap_detected",
            Self::TooShort => "too_short",
            Self::TooNoisy => "too_noisy",
            Self::Clipping => "clipping",
            Self::TargetNotFacing => "target_not_facing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateVerdict {
    pub accept_voice: bool,
    pub reason: GateReason,
    pub presenter_similarity: f32,
    pub quality_score: f32,
}

#[must_use]
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut na = 0.0_f64;
    let mut nb = 0.0_f64;
    for (x, y) in a.iter().zip(b.iter()) {
        if !x.is_finite() || !y.is_finite() {
            return 0.0;
        }
        let xf = f64::from(*x);
        let yf = f64::from(*y);
        dot += xf * yf;
        na += xf * xf;
        nb += yf * yf;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom <= 1e-12 {
        return 0.0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let sim = (dot / denom).clamp(-1.0, 1.0) as f32;
    sim
}

#[must_use]
pub fn gate_onboarding_audio(
    candidate_emb: &[f32],
    presenter_emb: Option<&[f32]>,
    snr_db: f32,
    clip_ratio: f32,
    duration_s: f32,
    overlap_detected: bool,
    target_facing: bool,
) -> GateVerdict {
    let presenter_sim = presenter_emb.map_or(0.0, |p| cosine_similarity(candidate_emb, p));
    if overlap_detected {
        return GateVerdict {
            accept_voice: false,
            reason: GateReason::OverlapDetected,
            presenter_similarity: presenter_sim,
            quality_score: 0.0,
        };
    }
    if presenter_sim >= PRESENTER_EXCLUDE_THRESHOLD {
        return GateVerdict {
            accept_voice: false,
            reason: GateReason::PresenterVoiceDetected,
            presenter_similarity: presenter_sim,
            quality_score: 0.0,
        };
    }
    if !duration_s.is_finite() || duration_s < MIN_DURATION_SECS {
        return GateVerdict {
            accept_voice: false,
            reason: GateReason::TooShort,
            presenter_similarity: presenter_sim,
            quality_score: 0.0,
        };
    }
    if !clip_ratio.is_finite() || clip_ratio > MAX_CLIP_RATIO {
        return GateVerdict {
            accept_voice: false,
            reason: GateReason::Clipping,
            presenter_similarity: presenter_sim,
            quality_score: 0.0,
        };
    }
    if !snr_db.is_finite() || snr_db < MIN_SNR_DB {
        return GateVerdict {
            accept_voice: false,
            reason: GateReason::TooNoisy,
            presenter_similarity: presenter_sim,
            quality_score: 0.0,
        };
    }
    if !target_facing && presenter_emb.is_none() {
        return GateVerdict {
            accept_voice: false,
            reason: GateReason::TargetNotFacing,
            presenter_similarity: presenter_sim,
            quality_score: 0.0,
        };
    }
    let snr_norm = ((snr_db - MIN_SNR_DB) / 18.0).clamp(0.0, 1.0);
    let dur_norm = ((duration_s - MIN_DURATION_SECS) / 3.0).clamp(0.0, 1.0);
    let sep_norm = (1.0 - presenter_sim.max(0.0)).clamp(0.0, 1.0);
    let quality = (0.45 * snr_norm + 0.25 * dur_norm + 0.30 * sep_norm).clamp(0.0, 1.0);
    GateVerdict {
        accept_voice: true,
        reason: GateReason::Accepted,
        presenter_similarity: presenter_sim,
        quality_score: quality,
    }
}
