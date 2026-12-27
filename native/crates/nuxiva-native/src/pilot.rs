use std::sync::Mutex;

use nuxiva_pilot_core::{
    AmbientEvent, AuditLedger, KillSwitchState, MacroDistiller, MacroStep, OwnerLock,
    PairingTicket, PilotError, PolicyGate, ProactivityArbiter, ProactivityDecision,
    SecurityContext, UiNode, UrgencyLevel, issue_pairing_ticket, plan_target, sanitize_input,
    scrub_pii, verify_pairing_ticket,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::errors::poisoned;

#[allow(clippy::needless_pass_by_value)]
fn pilot_error(error: PilotError) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn state_label(state: KillSwitchState) -> &'static str {
    match state {
        KillSwitchState::Idle => "idle",
        KillSwitchState::Active => "active",
        KillSwitchState::HaltedByUser => "halted_by_user",
        KillSwitchState::HaltedBySecurity => "halted_by_security",
    }
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustPilotEngine {
    gate: Mutex<PolicyGate>,
}

#[pymethods]
impl RustPilotEngine {
    #[new]
    #[pyo3(signature = (max_actions_per_session = 16))]
    fn new(max_actions_per_session: u32) -> Self {
        Self {
            gate: Mutex::new(PolicyGate::new(max_actions_per_session)),
        }
    }

    fn state(&self) -> PyResult<String> {
        let guard = self.gate.lock().map_err(|_| poisoned())?;
        Ok(String::from(state_label(guard.state())))
    }

    fn actions_remaining(&self) -> PyResult<u32> {
        let guard = self.gate.lock().map_err(|_| poisoned())?;
        Ok(guard.actions_remaining())
    }

    fn activate(&self) -> PyResult<()> {
        let mut guard = self.gate.lock().map_err(|_| poisoned())?;
        guard.activate().map_err(pilot_error)
    }

    fn halt_by_user(&self) -> PyResult<()> {
        let mut guard = self.gate.lock().map_err(|_| poisoned())?;
        guard.halt_by_user();
        Ok(())
    }

    fn reset(&self) -> PyResult<()> {
        let mut guard = self.gate.lock().map_err(|_| poisoned())?;
        guard.reset();
        Ok(())
    }

    fn authorize_step(
        &self,
        app_identifier: &str,
        window_title: &str,
        focused_is_password: bool,
        requires_owner_lock: bool,
        owner_verified: bool,
    ) -> PyResult<()> {
        let mut guard = self.gate.lock().map_err(|_| poisoned())?;
        let ctx = SecurityContext {
            app_identifier: sanitize_input(app_identifier).unwrap_or_default(),
            window_title: sanitize_input(window_title).unwrap_or_default(),
            focused_is_password,
            requires_owner_lock,
        };
        guard
            .authorize_step(&ctx, owner_verified)
            .map_err(pilot_error)
    }
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustMacroDistiller {
    inner: Mutex<MacroDistiller>,
}

#[pymethods]
impl RustMacroDistiller {
    #[new]
    #[pyo3(signature = (promotion_threshold = 3))]
    fn new(promotion_threshold: u32) -> Self {
        Self {
            inner: Mutex::new(MacroDistiller::new(promotion_threshold)),
        }
    }

    fn record_confirmed(&self, trigger_phrase: &str, steps_json: &str) -> PyResult<String> {
        let steps: Vec<MacroStep> = serde_json::from_str(steps_json)
            .map_err(|e| PyValueError::new_err(format!("invalid_steps_json: {e}")))?;
        let mut guard = self.inner.lock().map_err(|_| poisoned())?;
        let record = guard
            .record_confirmed(trigger_phrase, steps)
            .map_err(pilot_error)?;
        serde_json::to_string(&record)
            .map_err(|e| PyValueError::new_err(format!("serialize_macro_failed: {e}")))
    }

    fn match_promoted(&self, phrase: &str) -> PyResult<Option<String>> {
        let guard = self.inner.lock().map_err(|_| poisoned())?;
        match guard.match_promoted(phrase) {
            Some(found) => serde_json::to_string(found)
                .map(Some)
                .map_err(|e| PyValueError::new_err(format!("serialize_macro_failed: {e}"))),
            None => Ok(None),
        }
    }
}

#[pyfunction]
fn pilot_scrub_pii(text: &str) -> (String, u32) {
    let report = scrub_pii(text);
    (report.sanitized_text, report.redacted_count)
}

#[pyfunction]
fn pilot_plan_target(
    app_identifier: &str,
    window_title: &str,
    nodes_json: &str,
    query_label: &str,
) -> PyResult<String> {
    let nodes: Vec<UiNode> = serde_json::from_str(nodes_json)
        .map_err(|e| PyValueError::new_err(format!("invalid_nodes_json: {e}")))?;
    let plan =
        plan_target(app_identifier, window_title, &nodes, query_label).map_err(pilot_error)?;
    serde_json::to_string(&plan)
        .map_err(|e| PyValueError::new_err(format!("serialize_plan_failed: {e}")))
}

#[pyfunction]
fn pilot_issue_pairing(
    secret: &[u8],
    node_id: &str,
    now_epoch_ms: u64,
    ttl_ms: u64,
) -> PyResult<String> {
    let ticket =
        issue_pairing_ticket(secret, node_id, now_epoch_ms, ttl_ms).map_err(pilot_error)?;
    serde_json::to_string(&ticket)
        .map_err(|e| PyValueError::new_err(format!("serialize_ticket_failed: {e}")))
}

#[pyfunction]
fn pilot_verify_pairing(secret: &[u8], ticket_json: &str, now_epoch_ms: u64) -> PyResult<()> {
    let ticket: PairingTicket = serde_json::from_str(ticket_json)
        .map_err(|e| PyValueError::new_err(format!("invalid_ticket_json: {e}")))?;
    verify_pairing_ticket(secret, &ticket, now_epoch_ms).map_err(pilot_error)
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustAuditLedger {
    inner: Mutex<AuditLedger>,
}

#[pymethods]
impl RustAuditLedger {
    #[new]
    fn new() -> Self {
        Self {
            inner: Mutex::new(AuditLedger::new()),
        }
    }

    fn append(&self, actor: &str, action: &str, timestamp_ms: u64) -> PyResult<String> {
        let mut guard = self.inner.lock().map_err(|_| poisoned())?;
        let entry = guard
            .append(actor, action, timestamp_ms)
            .map_err(pilot_error)?;
        serde_json::to_string(&entry)
            .map_err(|e| PyValueError::new_err(format!("serialize_audit_failed: {e}")))
    }

    fn entries_json(&self) -> PyResult<String> {
        let guard = self.inner.lock().map_err(|_| poisoned())?;
        serde_json::to_string(guard.entries())
            .map_err(|e| PyValueError::new_err(format!("serialize_audit_failed: {e}")))
    }

    fn verify_chain(&self) -> PyResult<bool> {
        let guard = self.inner.lock().map_err(|_| poisoned())?;
        Ok(guard.verify_chain())
    }
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustProactivityArbiter {
    inner: Mutex<ProactivityArbiter>,
}

#[pymethods]
impl RustProactivityArbiter {
    #[new]
    #[pyo3(signature = (min_relevance = 60, cooldown_ms = 30000))]
    fn new(min_relevance: u8, cooldown_ms: u64) -> Self {
        Self {
            inner: Mutex::new(ProactivityArbiter::new(min_relevance, cooldown_ms)),
        }
    }

    fn set_quiet_hours(&self, active: bool) -> PyResult<()> {
        let mut guard = self.inner.lock().map_err(|_| poisoned())?;
        guard.set_quiet_hours(active);
        Ok(())
    }

    fn evaluate(
        &self,
        source: &str,
        summary: &str,
        urgency: &str,
        relevance_score: u8,
        timestamp_ms: u64,
    ) -> PyResult<String> {
        let level = match urgency {
            "low" => UrgencyLevel::Low,
            "high" => UrgencyLevel::High,
            "emergency" => UrgencyLevel::Emergency,
            _ => UrgencyLevel::Normal,
        };
        let event = AmbientEvent {
            source: String::from(source),
            summary: String::from(summary),
            urgency: level,
            relevance_score,
            timestamp_ms,
        };
        let mut guard = self.inner.lock().map_err(|_| poisoned())?;
        let decision = guard.evaluate(&event).map_err(pilot_error)?;
        Ok(String::from(match decision {
            ProactivityDecision::SpeakNow => "speak_now",
            ProactivityDecision::ShowWidgetOnly => "show_widget_only",
            ProactivityDecision::Suppress => "suppress",
        }))
    }
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustOwnerLock {
    inner: Mutex<OwnerLock>,
}

#[pymethods]
impl RustOwnerLock {
    #[new]
    #[pyo3(signature = (voiceprint_bytes, ttl_ms = 60000))]
    fn new(voiceprint_bytes: &[u8], ttl_ms: u64) -> PyResult<Self> {
        let lock = OwnerLock::enroll(voiceprint_bytes, ttl_ms).map_err(pilot_error)?;
        Ok(Self {
            inner: Mutex::new(lock),
        })
    }

    fn verify(&self, candidate_bytes: &[u8], now_epoch_ms: u64) -> PyResult<bool> {
        let mut guard = self.inner.lock().map_err(|_| poisoned())?;
        match guard.verify(candidate_bytes, now_epoch_ms) {
            Ok(()) => Ok(true),
            Err(PilotError::OwnerVerificationFailed) => Ok(false),
            Err(e) => Err(pilot_error(e)),
        }
    }

    fn is_unlocked(&self, now_epoch_ms: u64) -> PyResult<bool> {
        let guard = self.inner.lock().map_err(|_| poisoned())?;
        Ok(guard.is_unlocked(now_epoch_ms))
    }

    fn lock(&self) -> PyResult<()> {
        let mut guard = self.inner.lock().map_err(|_| poisoned())?;
        guard.lock();
        Ok(())
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustPilotEngine>()?;
    m.add_class::<RustMacroDistiller>()?;
    m.add_class::<RustAuditLedger>()?;
    m.add_class::<RustProactivityArbiter>()?;
    m.add_class::<RustOwnerLock>()?;
    m.add_function(wrap_pyfunction!(pilot_scrub_pii, m)?)?;
    m.add_function(wrap_pyfunction!(pilot_plan_target, m)?)?;
    m.add_function(wrap_pyfunction!(pilot_issue_pairing, m)?)?;
    m.add_function(wrap_pyfunction!(pilot_verify_pairing, m)?)?;
    Ok(())
}
