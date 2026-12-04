use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use capability_registry::Role;
use consent_core::Book;
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use reason_engine::{
    Checked, Config, Engine, Ledger, Mode, Prepared, Sample, SealedJournal, Switch, Verdict,
};
use reason_exec::{Call, Evidence, Executor, Failure, Invoker, Never, Outcome, Report, Status};

use crate::reason_consent::{ConsentGate, who};
use serde_json::{Value, json};

const JOURNAL_LIMIT: usize = 4_096;
const MAX_INPUT_BYTES: usize = 64 * 1024;

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn bounded(text: &str) -> PyResult<&str> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(PyValueError::new_err("reason.input.too_large"));
    }
    Ok(text)
}

fn role(text: &str) -> PyResult<Role> {
    serde_json::from_value(Value::String(text.to_owned()))
        .map_err(|_| PyValueError::new_err("reason.role.unknown"))
}

fn excluded(raw: Option<&str>) -> PyResult<Vec<String>> {
    match raw {
        Some(text) if !text.is_empty() => {
            let list: Vec<String> = serde_json::from_str(bounded(text)?).map_err(invalid)?;
            if list.len() > 64 {
                return Err(PyValueError::new_err("reason.exclude.too_many"));
            }
            Ok(list)
        }
        _ => Ok(Vec::new()),
    }
}

fn checked_json(checked: &Checked) -> Value {
    json!({
        "plan": checked.plan,
        "hash": checked.hash,
        "cached": checked.cached,
        "executable": checked.executable(),
        "levels": checked.validated.levels,
        "missing": checked.validated.missing,
        "approvals": checked.validated.approvals,
        "capabilities": checked.plan.steps.iter().filter_map(|s| s.capability.clone()).collect::<Vec<_>>(),
    })
}

fn status_key(status: &Status) -> &'static str {
    match status {
        Status::Done(_) => "done",
        Status::Replayed(_) => "replayed",
        Status::Contradicted => "contradicted",
        Status::Failed => "failed",
        Status::Denied => "denied",
        Status::AwaitingConsent(_) => "awaiting_consent",
        Status::Indeterminate => "indeterminate",
        Status::Missing => "missing",
        Status::Skipped => "skipped",
        Status::Cancelled => "cancelled",
    }
}

fn report_json(report: &Report) -> Value {
    let steps: Vec<Value> = report
        .steps
        .iter()
        .map(|s| {
            json!({
                "step": s.step,
                "status": status_key(&s.status),
                "output": s.status.output(),
                "attempts": s.attempts,
                "evidence": s.evidence.key(),
            })
        })
        .collect();
    let awaiting: Vec<Value> = report
        .awaiting()
        .into_iter()
        .map(|(step, consent)| json!({ "step": step, "consent": consent }))
        .collect();
    json!({ "complete": report.complete(), "needs_human": report.needs_human(), "unverified": report.unverified(), "awaiting": awaiting, "steps": steps })
}

struct PyInvoker {
    callable: Py<PyAny>,
    error: Option<PyErr>,
}

fn failure(text: &str) -> Failure {
    match text {
        "retryable" => Failure::Retryable,
        "not_started" => Failure::NotStarted,
        _ => Failure::Permanent,
    }
}

impl Invoker for PyInvoker {
    fn invoke(&mut self, call: &Call<'_>) -> Result<Outcome, Failure> {
        let args = serde_json::to_string(call.args).map_err(|_| Failure::NotStarted)?;
        Python::attach(|py| {
            let raw: String = match self
                .callable
                .call1(py, (call.capability, call.key, args))
                .and_then(|out| out.extract(py))
            {
                Ok(raw) => raw,
                Err(error) => {
                    self.error.get_or_insert(error);
                    return Err(Failure::Permanent);
                }
            };
            let parsed: Value = serde_json::from_str(&raw).map_err(|_| Failure::Permanent)?;
            if parsed.get("ok").and_then(Value::as_bool) == Some(true) {
                let evidence = match parsed.get("evidence") {
                    None => Evidence::Unverified,
                    Some(value) => value
                        .as_str()
                        .and_then(Evidence::parse)
                        .ok_or(Failure::Permanent)?,
                };
                let output = parsed
                    .get("output")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                return Ok(Outcome::new(output, evidence));
            }
            Err(failure(
                parsed
                    .get("failure")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ))
        })
    }
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustReasonEngine {
    inner: Mutex<Engine>,
    consent: Mutex<Book>,
}

impl RustReasonEngine {
    fn engine(&self) -> PyResult<MutexGuard<'_, Engine>> {
        self.inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("reason.engine.poisoned"))
    }
}

#[pymethods]
impl RustReasonEngine {
    #[new]
    #[pyo3(signature = (config_json=None))]
    fn new(config_json: Option<&str>) -> PyResult<Self> {
        let config = match config_json {
            Some(raw) => Config::parse(raw).map_err(invalid)?,
            None => Config::default(),
        };
        let book = Book::random().map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
        Ok(Self {
            inner: Mutex::new(Engine::new(config)),
            consent: Mutex::new(book),
        })
    }

    fn configure(&self, config_json: &str) -> PyResult<()> {
        let config = Config::parse(config_json).map_err(invalid)?;
        self.engine()?.configure(config).map_err(invalid)
    }

    fn config(&self) -> PyResult<String> {
        Ok(json!(self.engine()?.config()).to_string())
    }

    fn load_registry(&self, document: &str) -> PyResult<usize> {
        self.engine()?
            .load_registry(document.as_bytes())
            .map_err(invalid)
    }

    fn generation(&self) -> PyResult<u64> {
        Ok(self.engine()?.registry().generation())
    }

    #[staticmethod]
    #[pyo3(signature = (user, external=None))]
    fn understand_request(user: &str, external: Option<&str>) -> PyResult<String> {
        let request = Engine::understand_request(user, external).map_err(invalid)?;
        Ok(json!({ "system": request.system, "user": request.user, "external": request.external, "schema": request.schema }).to_string())
    }

    #[staticmethod]
    fn goal(raw_goal: &str, user: &str) -> PyResult<String> {
        let goal = Engine::goal(bounded(raw_goal)?, user).map_err(invalid)?;
        Ok(json!(goal).to_string())
    }

    #[pyo3(signature = (raw_goal, user, role_name, now_ms, exclude_json=None))]
    fn prepare(
        &self,
        raw_goal: &str,
        user: &str,
        role_name: &str,
        now_ms: u64,
        exclude_json: Option<&str>,
    ) -> PyResult<String> {
        let goal = Engine::goal(bounded(raw_goal)?, user).map_err(invalid)?;
        let role = role(role_name)?;
        let exclude = excluded(exclude_json)?;
        Ok(match self
            .engine()?
            .prepare_excluding(&goal, user, role, now_ms, &exclude)
        {
            Prepared::Cached(checked) => {
                json!({ "kind": "cached", "checked": checked_json(&checked) })
            }
            Prepared::Ask(request) => json!({ "kind": "ask", "request": request }),
        }
        .to_string())
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (raw_goal, user, role_name, raw_plan, listed_json, attempt, now_ms, exclude_json=None))]
    fn accept(
        &self,
        raw_goal: &str,
        user: &str,
        role_name: &str,
        raw_plan: &str,
        listed_json: &str,
        attempt: u8,
        now_ms: u64,
        exclude_json: Option<&str>,
    ) -> PyResult<String> {
        let goal = Engine::goal(bounded(raw_goal)?, user).map_err(invalid)?;
        let role = role(role_name)?;
        let listed: Vec<String> = serde_json::from_str(bounded(listed_json)?).map_err(invalid)?;
        let exclude = excluded(exclude_json)?;
        let mut engine = self.engine()?;
        Ok(match engine.accept_excluding(
            &goal,
            user,
            role,
            bounded(raw_plan)?,
            &listed,
            attempt,
            &exclude,
        ) {
            Verdict::Accepted(checked) => {
                if exclude.is_empty() {
                    engine.remember(&goal, &checked, now_ms);
                }
                json!({ "kind": "accepted", "checked": checked_json(&checked) })
            }
            Verdict::Retry { code, request } => {
                json!({ "kind": "retry", "code": code, "request": request })
            }
            Verdict::Rejected(code) => json!({ "kind": "rejected", "code": code }),
        }
        .to_string())
    }

    fn forget(&self, raw_goal: &str, user: &str) -> PyResult<()> {
        let goal = Engine::goal(bounded(raw_goal)?, user).map_err(invalid)?;
        self.engine()?.forget(&goal);
        Ok(())
    }

    fn mission_admit(&self, contract_json: &str, plan_json: &str) -> PyResult<String> {
        let contract = reason_mission::Contract::parse(bounded(contract_json)?).map_err(invalid)?;
        let plan = reason_plan::parse(bounded(plan_json)?).map_err(invalid)?;
        let guard = self.engine()?;
        let breach = reason_engine::mission_admit(&guard, &contract, &plan);
        Ok(json!({
            "ok": breach.is_none(),
            "breach": breach.as_ref().map(reason_mission::Breach::code),
            "step": breach.as_ref().and_then(reason_mission::Breach::index),
        })
        .to_string())
    }

    #[staticmethod]
    fn mission_judge(contract_json: &str, plan_json: &str, steps_json: &str) -> PyResult<String> {
        let contract = reason_mission::Contract::parse(bounded(contract_json)?).map_err(invalid)?;
        let plan = reason_plan::parse(bounded(plan_json)?).map_err(invalid)?;
        let steps: Vec<(String, String, String)> =
            serde_json::from_str(bounded(steps_json)?).map_err(invalid)?;
        let unmet = match reason_engine::mission_judge(&contract, &plan, &steps) {
            reason_mission::Verdict::Met => Vec::new(),
            reason_mission::Verdict::Unmet(list) => list,
        };
        Ok(json!({ "met": unmet.is_empty(), "unmet": unmet }).to_string())
    }

    fn replan(
        &self,
        plan_json: &str,
        statuses_json: &str,
        tracker_json: Option<&str>,
    ) -> PyResult<String> {
        let plan = reason_plan::parse(bounded(plan_json)?).map_err(invalid)?;
        let statuses: Vec<(String, String)> =
            serde_json::from_str(bounded(statuses_json)?).map_err(invalid)?;
        let mut tracker = match tracker_json {
            Some(text) if !text.is_empty() => {
                reason_replan::Tracker::from_json(bounded(text)?).map_err(invalid)?
            }
            _ => reason_replan::Tracker::new(),
        };
        let guard = self.engine()?;
        let verdict = reason_engine::replan_decide(&guard, &plan, &statuses, &mut tracker);
        let (kind, exclude, reason) = match verdict {
            reason_engine::Replan::Nothing => ("nothing", Vec::new(), ""),
            reason_engine::Replan::Again { exclude } => ("again", exclude, ""),
            reason_engine::Replan::Human => ("human", Vec::new(), ""),
            reason_engine::Replan::Stop(reason) => ("stop", Vec::new(), reason),
        };
        Ok(json!({ "decision": kind, "exclude": exclude, "reason": reason, "tracker": tracker.to_json().map_err(invalid)? }).to_string())
    }

    #[staticmethod]
    fn compare(plan_json: &str, legacy_json: &str) -> PyResult<String> {
        let plan = reason_plan::parse(bounded(plan_json)?).map_err(invalid)?;
        let legacy: Vec<String> = serde_json::from_str(bounded(legacy_json)?).map_err(invalid)?;
        let refs: Vec<&str> = legacy.iter().map(String::as_str).collect();
        let agreement = Engine::compare(&plan, &refs);
        Ok(json!({ "shared": agreement.shared, "only_new": agreement.only_new, "only_old": agreement.only_old, "matches": agreement.matches() }).to_string())
    }

    fn checkability(&self, plan_json: &str) -> PyResult<(bool, bool)> {
        let plan = reason_plan::parse(bounded(plan_json)?).map_err(invalid)?;
        Ok(self.engine()?.checkability(&plan))
    }

    fn record(&self, sample_json: &str, now_ms: u64) -> PyResult<()> {
        let sample: Sample = serde_json::from_str(bounded(sample_json)?).map_err(invalid)?;
        self.engine()?.record(&sample, now_ms);
        Ok(())
    }

    fn status(&self, now_ms: u64) -> PyResult<String> {
        let engine = self.engine()?;
        let (size, hits, misses) = engine.cache_stats();
        Ok(json!({
            "gate": engine.status(now_ms),
            "switch": engine.mode(),
            "capabilities": engine.registry().len(),
            "generation": engine.registry().generation(),
            "cache": { "size": size, "hits": hits, "misses": misses },
        })
        .to_string())
    }

    fn set_mode(&self, mode: &str, force: bool, now_ms: u64) -> PyResult<String> {
        let target = Mode::parse(mode).map_err(invalid)?;
        let mut engine = self.engine()?;
        engine.set_mode(target, force, now_ms).map_err(invalid)?;
        Ok(json!(engine.mode()).to_string())
    }

    fn restore(&self, switch_json: &str) -> PyResult<()> {
        let switch: Switch = serde_json::from_str(bounded(switch_json)?).map_err(invalid)?;
        self.engine()?.restore(switch);
        Ok(())
    }

    fn kill(&self) -> PyResult<()> {
        self.engine()?.kill();
        Ok(())
    }

    fn ledger(&self) -> PyResult<String> {
        self.engine()?.ledger().to_json().map_err(invalid)
    }

    fn load_ledger(&self, raw: &str) -> PyResult<()> {
        let ledger = Ledger::parse(raw).map_err(invalid)?;
        self.engine()?.load_ledger(ledger);
        Ok(())
    }

    fn reset_ledger(&self) -> PyResult<()> {
        self.engine()?.reset_ledger();
        Ok(())
    }

    fn consent_pending(&self, who_json: &str, now_ms: u64) -> PyResult<String> {
        let asker = who(who_json)?;
        let book = self
            .consent
            .lock()
            .map_err(|_| PyRuntimeError::new_err("consent.poisoned"))?;
        Ok(json!(book.pending(&asker, now_ms)).to_string())
    }

    fn consent_decide(
        &self,
        consent_id: &str,
        who_json: &str,
        approve: bool,
        now_ms: u64,
    ) -> PyResult<()> {
        let asker = who(who_json)?;
        self.consent
            .lock()
            .map_err(|_| PyRuntimeError::new_err("consent.poisoned"))?
            .decide(consent_id, &asker, approve, now_ms)
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (raw_goal, user, role_name, plan_json, journal_dir, key, invoker, who_json=None, now_ms=0))]
    fn execute(
        &self,
        py: Python<'_>,
        raw_goal: &str,
        user: &str,
        role_name: &str,
        plan_json: &str,
        journal_dir: &str,
        key: &[u8],
        invoker: Py<PyAny>,
        who_json: Option<&str>,
        now_ms: u64,
    ) -> PyResult<String> {
        let asker = who_json.map(who).transpose()?;
        let key: [u8; 32] = key
            .try_into()
            .map_err(|_| PyValueError::new_err("reason.journal.key"))?;
        let goal = Engine::goal(bounded(raw_goal)?, user).map_err(invalid)?;
        let role = role(role_name)?;
        let (registry, checked) = {
            let engine = self.engine()?;
            let checked = engine
                .check(&goal, role, bounded(plan_json)?, None)
                .map_err(PyValueError::new_err)?;
            (engine.registry().clone(), checked)
        };
        if !checked.executable() {
            return Err(PyValueError::new_err("reason.plan.not_executable"));
        }
        let path = Path::new(journal_dir).join(format!("{}.journal", checked.hash));
        let mut caller = PyInvoker {
            callable: invoker,
            error: None,
        };
        let outcome = py.detach(|| {
            let journal = SealedJournal::open(&path, key, JOURNAL_LIMIT)?;
            let gate = ConsentGate {
                book: &self.consent,
                who: asker,
                now_ms,
            };
            let mut executor = Executor::new(&registry, &mut caller, gate, journal, Never);
            executor.run(&checked.plan, &checked.validated, &goal, &checked.hash)
        });
        if let Some(error) = caller.error.take() {
            return Err(error);
        }
        let report = outcome.map_err(invalid)?;
        Ok(report_json(&report).to_string())
    }
}

impl Invoker for &mut PyInvoker {
    fn invoke(&mut self, call: &Call<'_>) -> Result<Outcome, Failure> {
        (**self).invoke(call)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustReasonEngine>()?;
    Ok(())
}
