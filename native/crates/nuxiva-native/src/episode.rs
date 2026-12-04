use std::sync::{Mutex, MutexGuard};

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use reason_episode::{Book, Episode, FollowUp, MAX_BOOK_BYTES, Provenance};
use reason_reward::{Key, Signal, StepOutcome, Subject, score};
use serde_json::Value;

const TASK: &str = "chat";

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn parse<T: serde::de::DeserializeOwned>(raw: &str, what: &'static str) -> PyResult<T> {
    serde_json::from_value(Value::String(raw.to_owned()))
        .map_err(|_| PyValueError::new_err(format!("episode.unknown.{what}")))
}

fn key_of(capability: &str) -> PyResult<Key> {
    Key::new(Subject::Capability, capability, TASK).map_err(invalid)
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustEpisodeBook {
    inner: Mutex<Book>,
}

impl RustEpisodeBook {
    fn lock(&self) -> PyResult<MutexGuard<'_, Book>> {
        self.inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("episode.poisoned"))
    }
}

#[pymethods]
impl RustEpisodeBook {
    #[new]
    #[pyo3(signature = (state=None))]
    fn new(state: Option<&str>) -> PyResult<Self> {
        let book = match state {
            Some(text) if !text.is_empty() => {
                if text.len() > MAX_BOOK_BYTES {
                    return Err(PyValueError::new_err("episode.too_large"));
                }
                Book::from_json(text).map_err(invalid)?
            }
            _ => Book::new(),
        };
        Ok(Self {
            inner: Mutex::new(book),
        })
    }

    fn record(
        &self,
        capability: &str,
        status: &str,
        follow_up: &str,
        verified: bool,
        shape: &str,
        day: u32,
    ) -> PyResult<String> {
        let outcome: StepOutcome = parse(status, "status")?;
        let follow: FollowUp = parse(follow_up, "follow_up")?;
        let reward = score(&[Signal::Step { outcome }]).map_err(invalid)?;
        let provenance = if verified {
            Provenance::Verified
        } else {
            Provenance::SelfClaimed
        };
        let episode = Episode::new(key_of(capability)?, &reward, follow, provenance, shape, day)
            .map_err(invalid)?;
        let verdict = self.lock()?.record(&episode).map_err(invalid)?;
        serde_json::to_string(&verdict).map_err(invalid)
    }

    fn ready(&self, day: u32) -> PyResult<String> {
        serde_json::to_string(&self.lock()?.ready(day)).map_err(invalid)
    }

    fn mark_run(&self, capability: &str, day: u32) -> PyResult<()> {
        self.lock()?
            .mark_run(&key_of(capability)?, day)
            .map_err(invalid)
    }

    fn snapshot(&self) -> PyResult<String> {
        self.lock()?.to_json().map_err(invalid)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustEpisodeBook>()?;
    Ok(())
}
