#![allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]

use nuxiva_onboarding_core::{
    OnboardingSession, detect_name_collisions, gate_onboarding_audio, phonetic_signature,
    reason_next_step, resolve_relation_policy, spelling_variants,
};
use pyo3::prelude::*;
use pyo3::types::PyDict;

#[pyclass(module = "nuxiva_native", name = "RustOnboardingSession")]
#[derive(Debug)]
pub struct RustOnboardingSession {
    inner: OnboardingSession,
}

#[pymethods]
impl RustOnboardingSession {
    #[new]
    fn new(
        session_id: String,
        presenter_slug: String,
        target_name: String,
        target_slug: String,
        relation_hint: String,
        unknown_tracks: Vec<u64>,
        now: f64,
    ) -> Self {
        Self {
            inner: OnboardingSession::start(
                session_id,
                presenter_slug,
                target_name,
                target_slug,
                relation_hint,
                &unknown_tracks,
                now,
            ),
        }
    }

    fn lock_track(&mut self, track_id: u64, now: f64) -> bool {
        self.inner.lock_track(track_id, now)
    }

    fn set_consent(&mut self, granted: bool, now: f64) -> &'static str {
        self.inner.set_consent(granted, now).as_str()
    }

    fn check_ttl(&mut self, now: f64) -> &'static str {
        self.inner.check_ttl(now).as_str()
    }

    fn set_chat_opt_out(&mut self, opt_out: bool, now: f64) {
        self.inner.set_chat_opt_out(opt_out, now);
    }

    fn record_progress(&mut self, face_pct: u8, traits_pct: u8, voice_pct: u8, now: f64) {
        self.inner
            .record_progress(face_pct, traits_pct, voice_pct, now);
    }

    fn mark_slot_filled(&mut self, slot: &str, now: f64) {
        self.inner.mark_slot_filled(slot, now);
    }

    fn mark_trait_observed(&mut self, trait_name: &str, now: f64) {
        self.inner.mark_trait_observed(trait_name, now);
    }

    fn mark_slot_asked(&mut self, slot: &str, now: f64) {
        self.inner.mark_slot_asked(slot, now);
    }

    fn complete(&mut self, now: f64) {
        self.inner.complete(now);
    }

    fn abort(&mut self, now: f64) {
        self.inner.abort(now);
    }

    fn can_persist(&self) -> bool {
        self.inner.can_persist()
    }

    fn reason<'py>(
        &self,
        py: Python<'py>,
        existing_people: Vec<(String, String)>,
        last_utterance_words: usize,
    ) -> PyResult<Bound<'py, PyDict>> {
        let decision = reason_next_step(&self.inner, &existing_people, last_utterance_words);
        let d = PyDict::new(py);
        d.set_item("action", decision.action.as_str())?;
        d.set_item("topic", decision.topic)?;
        d.set_item("uncertainty", decision.uncertainty)?;
        d.set_item("self_answered", decision.self_answered)?;
        d.set_item("candidates", decision.candidates)?;
        d.set_item("collision_slugs", decision.collision_slugs)?;
        Ok(d)
    }

    fn snapshot<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        d.set_item("session_id", &self.inner.session_id)?;
        d.set_item("presenter_slug", &self.inner.presenter_slug)?;
        d.set_item("target_name", &self.inner.target_name)?;
        d.set_item("target_slug", &self.inner.target_slug)?;
        d.set_item("relation_hint", &self.inner.relation_hint)?;
        d.set_item("locked_track_id", self.inner.locked_track_id)?;
        d.set_item("phase", self.inner.phase.as_str())?;
        d.set_item("consent_granted", self.inner.consent_granted)?;
        d.set_item("chat_opt_out", self.inner.chat_opt_out)?;
        d.set_item("questions_asked", self.inner.questions_asked)?;
        d.set_item("face_pct", self.inner.progress.face_pct)?;
        d.set_item("traits_pct", self.inner.progress.traits_pct)?;
        d.set_item("voice_pct", self.inner.progress.voice_pct)?;
        d.set_item("overall_pct", self.inner.progress.overall_pct())?;
        d.set_item("facts_count", self.inner.progress.facts_count)?;
        let filled: Vec<String> = self.inner.filled_slots.iter().cloned().collect();
        let traits: Vec<String> = self.inner.observed_traits.iter().cloned().collect();
        d.set_item("filled_slots", filled)?;
        d.set_item("observed_traits", traits)?;
        Ok(d)
    }
}

#[pyfunction]
#[pyo3(signature = (candidate_emb, presenter_emb, snr_db, clip_ratio, duration_s, overlap_detected, target_facing))]
pub fn onboarding_gate_audio(
    py: Python<'_>,
    candidate_emb: Vec<f32>,
    presenter_emb: Option<Vec<f32>>,
    snr_db: f32,
    clip_ratio: f32,
    duration_s: f32,
    overlap_detected: bool,
    target_facing: bool,
) -> PyResult<Bound<'_, PyDict>> {
    let v = gate_onboarding_audio(
        &candidate_emb,
        presenter_emb.as_deref(),
        snr_db,
        clip_ratio,
        duration_s,
        overlap_detected,
        target_facing,
    );
    let d = PyDict::new(py);
    d.set_item("accept_voice", v.accept_voice)?;
    d.set_item("reason", v.reason.as_str())?;
    d.set_item("presenter_similarity", v.presenter_similarity)?;
    d.set_item("quality_score", v.quality_score)?;
    Ok(d)
}

#[pyfunction]
pub fn onboarding_relation_policy<'py>(
    py: Python<'py>,
    raw_relation: &str,
    presenter_role: &str,
    presenter_auth: &str,
) -> PyResult<Bound<'py, PyDict>> {
    let p = resolve_relation_policy(raw_relation, presenter_role, presenter_auth);
    let d = PyDict::new(py);
    d.set_item("canonical_relation", p.canonical_relation)?;
    d.set_item("inverse_relation", p.inverse_relation)?;
    d.set_item("role", p.role)?;
    d.set_item("authorization", p.authorization)?;
    d.set_item("membership", p.membership)?;
    Ok(d)
}

#[pyfunction]
pub fn onboarding_name_analysis<'py>(
    py: Python<'py>,
    name: &str,
    existing_people: Vec<(String, String)>,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("phonetic", phonetic_signature(name))?;
    d.set_item("variants", spelling_variants(name))?;
    d.set_item("collisions", detect_name_collisions(name, &existing_people))?;
    Ok(d)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustOnboardingSession>()?;
    m.add_function(wrap_pyfunction!(onboarding_gate_audio, m)?)?;
    m.add_function(wrap_pyfunction!(onboarding_relation_policy, m)?)?;
    m.add_function(wrap_pyfunction!(onboarding_name_analysis, m)?)?;
    Ok(())
}
