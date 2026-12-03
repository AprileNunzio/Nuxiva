use nuxiva_update_core::{Pipeline, Revision, StageStatus};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use serde::Serialize;
use std::path::PathBuf;

const MAX_INPUT: usize = 16 * 1024 * 1024;

fn bounded(raw: &str) -> PyResult<&str> {
    if raw.len() > MAX_INPUT {
        return Err(PyValueError::new_err("update input too large"));
    }
    Ok(raw)
}

fn to_json<T: Serialize>(value: &T) -> PyResult<String> {
    serde_json::to_string(value).map_err(|e| PyRuntimeError::new_err(e.to_string()))
}

fn stage_status(raw: &str) -> PyResult<StageStatus> {
    match raw {
        "running" => Ok(StageStatus::Running),
        "done" => Ok(StageStatus::Done),
        "skipped" => Ok(StageStatus::Skipped),
        "failed" => Ok(StageStatus::Failed),
        _ => Err(PyValueError::new_err("invalid stage status")),
    }
}

#[pyfunction]
pub fn update_valid_rev(rev: &str) -> bool {
    Revision::parse(rev).is_ok()
}

#[pyfunction]
pub fn update_signature(raw: &str, exit_code: i32) -> PyResult<String> {
    to_json(&nuxiva_update_core::evaluate(bounded(raw)?, exit_code))
}

#[pyfunction]
pub fn update_verify_tree(py: Python<'_>, root: &str, ls_tree_z: &str) -> PyResult<String> {
    let entries = nuxiva_update_core::parse_ls_tree(bounded(ls_tree_z)?);
    let root = PathBuf::from(root);
    let report = py.detach(|| nuxiva_update_core::verify(&root, &entries));
    to_json(&report)
}

#[pyfunction]
pub fn update_impact(name_status_z: &str) -> PyResult<String> {
    to_json(&nuxiva_update_core::analyze(bounded(name_status_z)?))
}

#[pyfunction]
pub fn update_changelog(log: &str) -> PyResult<String> {
    to_json(&nuxiva_update_core::parse_oneline(bounded(log)?))
}

#[pyfunction]
pub fn update_release_notes(files_json: &str) -> PyResult<String> {
    let files: Vec<(String, String)> = serde_json::from_str(bounded(files_json)?)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    to_json(&nuxiva_update_core::release_notes::digest(&files))
}

#[pyfunction]
pub fn update_fleet_sanitize(raw_json: &str, now: f64) -> PyResult<Option<String>> {
    let value: serde_json::Value = serde_json::from_str(bounded(raw_json)?)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    nuxiva_update_core::fleet::sanitize(&value, now)
        .map(|report| to_json(&report))
        .transpose()
}

#[pyfunction]
pub fn update_reconcile(input_json: &str) -> PyResult<String> {
    let value: serde_json::Value = serde_json::from_str(bounded(input_json)?)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let plan = nuxiva_update_core::reconcile::plan_value(&value)
        .ok_or_else(|| PyValueError::new_err("invalid reconcile input"))?;
    to_json(&plan)
}

#[pyfunction]
pub fn update_fleet_overview(input_json: &str) -> PyResult<String> {
    let value: serde_json::Value = serde_json::from_str(bounded(input_json)?)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    to_json(&nuxiva_update_core::fleet::overview(&value))
}

#[pyfunction]
#[pyo3(signature = (state, stage, status, now))]
pub fn update_pipeline_advance(
    state: Option<&str>,
    stage: &str,
    status: &str,
    now: f64,
) -> PyResult<String> {
    let mut pipeline = match state {
        Some(raw) if !raw.is_empty() => serde_json::from_str::<Pipeline>(bounded(raw)?)
            .map_err(|e| PyValueError::new_err(e.to_string()))?,
        _ => Pipeline::default(),
    };
    pipeline
        .advance(stage, stage_status(status)?, now)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    to_json(&pipeline)
}

#[pyfunction]
pub fn update_system_parse(raw: &str) -> PyResult<String> {
    to_json(&nuxiva_update_core::system::parse_simulation(bounded(raw)?))
}

#[pyfunction]
pub fn update_system_plan(
    raw: &str,
    nuxiva_available: bool,
    nuxiva_target: &str,
) -> PyResult<String> {
    let sim = nuxiva_update_core::system::parse_simulation(bounded(raw)?);
    to_json(&nuxiva_update_core::system::build_plan(
        &sim,
        nuxiva_available,
        nuxiva_target,
    ))
}

#[pyfunction]
pub fn update_system_auto_config(enabled: bool) -> PyResult<String> {
    to_json(&nuxiva_update_core::system::render_auto_config(enabled))
}

#[pyfunction]
pub fn update_valid_package(name: &str) -> bool {
    nuxiva_update_core::system::valid_package_name(name)
}

#[pyfunction]
pub fn update_apt_line(raw: &str) -> PyResult<String> {
    to_json(&nuxiva_update_core::apt_stream::classify(bounded(raw)?))
}

#[pyfunction]
pub fn update_apt_percent(summary_json: &str, unpacked: u32, configured: u32) -> PyResult<u8> {
    let summary: Option<nuxiva_update_core::AptSummary> =
        serde_json::from_str(bounded(summary_json)?)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(nuxiva_update_core::apt_stream::upgrade_percent(
        summary.as_ref(),
        unpacked,
        configured,
    ))
}

#[pyfunction]
pub fn update_build_eta(sample_json: &str) -> PyResult<String> {
    let sample: nuxiva_update_core::BuildSample = serde_json::from_str(bounded(sample_json)?)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    to_json(&nuxiva_update_core::build_eta::estimate(&sample))
}
