use std::sync::Mutex;

use nuxiva_pilot_core::{
    KillSwitchState, MacroDistiller, MacroStep, PairingTicket, PilotError, PolicyGate,
    SecurityContext, UiNode, issue_pairing_ticket, plan_target, sanitize_input, scrub_pii,
    verify_pairing_ticket,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::errors::poisoned;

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
        guard.authorize_step(&ctx, owner_verified).map_err(pilot_error)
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
        let record = guard.record_confirmed(trigger_phrase, steps).map_err(pilot_error)?;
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
    let plan = plan_target(app_identifier, window_title, &nodes, query_label)
        .map_err(pilot_error)?;
    serde_json::to_string(&plan)
        .map_err(|e| PyValueError::new_err(format!("serialize_plan_failed: {e}")))
}

#[pyfunction]
fn pilot_issue_pairing(secret: &[u8], node_id: &str, now_epoch_ms: u64, ttl_ms: u64) -> PyResult<String> {
    let ticket = issue_pairing_ticket(secret, node_id, now_epoch_ms, ttl_ms).map_err(pilot_error)?;
    serde_json::to_string(&ticket)
        .map_err(|e| PyValueError::new_err(format!("serialize_ticket_failed: {e}")))
}

#[pyfunction]
fn pilot_verify_pairing(secret: &[u8], ticket_json: &str, now_epoch_ms: u64) -> PyResult<()> {
    let ticket: PairingTicket = serde_json::from_str(ticket_json)
        .map_err(|e| PyValueError::new_err(format!("invalid_ticket_json: {e}")))?;
    verify_pairing_ticket(secret, &ticket, now_epoch_ms).map_err(pilot_error)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustPilotEngine>()?;
    m.add_class::<RustMacroDistiller>()?;
    m.add_function(wrap_pyfunction!(pilot_scrub_pii, m)?)?;
    m.add_function(wrap_pyfunction!(pilot_plan_target, m)?)?;
    m.add_function(wrap_pyfunction!(pilot_issue_pairing, m)?)?;
    m.add_function(wrap_pyfunction!(pilot_verify_pairing, m)?)?;
    Ok(())
}
