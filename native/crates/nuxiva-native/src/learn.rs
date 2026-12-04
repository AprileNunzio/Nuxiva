use std::path::Path;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use reason_learn::{
    GitStore, LearnError, MAX_MANIFEST_BYTES, Outcome, Receipt, apply_committed, parse,
    undo_committed,
};
use serde_json::json;

fn invalid(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn store_error(error: &LearnError) -> PyErr {
    invalid(error)
}

fn open(root: &str) -> PyResult<GitStore> {
    GitStore::open(Path::new(root)).map_err(|_| PyValueError::new_err("learn.store"))
}

#[pyfunction]
#[pyo3(name = "learn_init")]
fn init(root: &str) -> PyResult<bool> {
    GitStore::init(Path::new(root)).map_err(|_| PyValueError::new_err("learn.store"))?;
    Ok(true)
}

#[pyfunction]
#[pyo3(name = "learn_apply")]
fn apply_manifest(py: Python<'_>, root: &str, manifest: &str) -> PyResult<String> {
    if manifest.len() > MAX_MANIFEST_BYTES {
        return Err(PyValueError::new_err("learn.invalid.size"));
    }
    let parsed = parse(manifest).map_err(|e| store_error(&e))?;
    let mut store = open(root)?;
    let outcome = py
        .detach(|| apply_committed(&mut store, &parsed))
        .map_err(|e| store_error(&e))?;
    let value = match outcome {
        Outcome::Applied(receipt) => json!({"mode": "applied", "receipt": receipt}),
        Outcome::DryRun(paths) => json!({"mode": "dry_run", "paths": paths}),
    };
    serde_json::to_string(&value).map_err(invalid)
}

#[pyfunction]
#[pyo3(name = "learn_undo")]
fn undo_receipt(py: Python<'_>, root: &str, receipt: &str) -> PyResult<()> {
    if receipt.len() > MAX_MANIFEST_BYTES {
        return Err(PyValueError::new_err("learn.invalid.size"));
    }
    let parsed: Receipt = serde_json::from_str(receipt)
        .map_err(|_| PyValueError::new_err("learn.invalid.receipt"))?;
    let mut store = open(root)?;
    py.detach(|| undo_committed(&mut store, &parsed))
        .map_err(|e| store_error(&e))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(init, m)?)?;
    m.add_function(wrap_pyfunction!(apply_manifest, m)?)?;
    m.add_function(wrap_pyfunction!(undo_receipt, m)?)?;
    Ok(())
}
