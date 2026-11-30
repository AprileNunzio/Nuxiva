use std::sync::Mutex;

use consent_core::{Book, Lookup, Who};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use reason_exec::{Approval, ApprovalGate, Call};

const MAX_WHO_BYTES: usize = 512;

pub struct ConsentGate<'a> {
    pub book: &'a Mutex<Book>,
    pub who: Option<Who>,
    pub now_ms: u64,
}

impl ApprovalGate for ConsentGate<'_> {
    fn approve(&mut self, _step: &str, call: &Call<'_>) -> Approval {
        let Some(who) = &self.who else {
            return Approval::Denied;
        };
        let Ok(mut book) = self.book.lock() else {
            return Approval::Denied;
        };
        match book.lookup(call.key, self.now_ms) {
            Ok(Lookup::Approved) => Approval::Granted,
            Ok(Lookup::Denied) | Err(_) => Approval::Denied,
            Ok(Lookup::Pending(id)) => Approval::Pending(id),
            Ok(Lookup::Missing) => book
                .issue(call.key, call.capability, call.args, who, self.now_ms)
                .map_or(Approval::Denied, Approval::Pending),
        }
    }
}

pub fn who(raw: &str) -> PyResult<Who> {
    if raw.len() > MAX_WHO_BYTES {
        return Err(PyValueError::new_err("consent.invalid.who"));
    }
    let parsed: Who =
        serde_json::from_str(raw).map_err(|_| PyValueError::new_err("consent.invalid.who"))?;
    parsed
        .validate()
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(parsed)
}
