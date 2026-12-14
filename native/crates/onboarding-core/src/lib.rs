pub mod audio_gate;
pub mod reasoning;
pub mod relation_policy;
pub mod state;

#[cfg(test)]
mod tests;

pub use audio_gate::{
    GateReason, GateVerdict, MAX_CLIP_RATIO, MIN_DURATION_SECS, MIN_SNR_DB,
    PRESENTER_EXCLUDE_THRESHOLD, cosine_similarity, gate_onboarding_audio,
};
pub use reasoning::{
    ReasoningAction, ReasoningDecision, detect_name_collisions, levenshtein_distance,
    phonetic_signature, reason_next_step, spelling_variants,
};
pub use relation_policy::{RelationPolicy, resolve_relation_policy};
pub use state::{
    BiometricProgress, EPHEMERAL_TTL_SECS, MAX_CHAT_QUESTIONS, OnboardingSession, Phase,
};
