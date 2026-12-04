use std::sync::{Mutex, MutexGuard};

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use reason_incident::{Desk, MAX_STATE_BYTES, mask};

const MAX_TEXT_BYTES: usize = 16 * 1024;

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn bounded(text: &str) -> PyResult<&str> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(PyValueError::new_err("incident.input.too_large"));
    }
    Ok(text)
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustIncidentDesk {
    inner: Mutex<Desk>,
}

impl RustIncidentDesk {
    fn lock(&self) -> PyResult<MutexGuard<'_, Desk>> {
        self.inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("incident.poisoned"))
    }
}

#[pymethods]
impl RustIncidentDesk {
    #[new]
    #[pyo3(signature = (state=None))]
    fn new(state: Option<&str>) -> PyResult<Self> {
        let desk = match state {
            Some(text) if !text.is_empty() => {
                if text.len() > MAX_STATE_BYTES {
                    return Err(PyValueError::new_err("incident.input.too_large"));
                }
                Desk::from_json(text).map_err(invalid)?
            }
            _ => Desk::new(),
        };
        Ok(Self {
            inner: Mutex::new(desk),
        })
    }

    fn record(&self, source: &str, text: &str, day: u32) -> PyResult<String> {
        let observation = self
            .lock()?
            .record(source, bounded(text)?, day)
            .map_err(invalid)?;
        serde_json::to_string(&observation).map_err(invalid)
    }

    fn decide(&self, fingerprint: &str, retryable: bool) -> PyResult<String> {
        let action = self
            .lock()?
            .decide(fingerprint, retryable)
            .map_err(invalid)?;
        Ok(action.key().to_owned())
    }

    fn recovered(&self, fingerprint: &str) -> PyResult<()> {
        self.lock()?.recovered(fingerprint).map_err(invalid)
    }

    fn open(&self) -> PyResult<String> {
        let guard = self.lock()?;
        serde_json::to_string(&guard.open()).map_err(invalid)
    }

    fn snapshot(&self) -> PyResult<String> {
        self.lock()?.to_json().map_err(invalid)
    }
}

#[pyfunction]
#[pyo3(name = "incident_mask")]
fn mask_text(text: &str) -> PyResult<String> {
    Ok(mask(bounded(text)?))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustIncidentDesk>()?;
    m.add_function(wrap_pyfunction!(mask_text, m)?)?;
    Ok(())
}
