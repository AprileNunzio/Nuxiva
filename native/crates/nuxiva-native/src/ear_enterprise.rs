use std::sync::Mutex;

use nuxiva_ear_core::{
    AttributionFusionInput, CrdtIdiolectRow, MAX_UTTERANCE_SAMPLES, MicTelemetry, fuse_attribution,
    merge_crdt_rows, score_enrollment_step,
};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

fn lock_error() -> PyErr {
    PyRuntimeError::new_err("ear.telemetry.poisoned")
}

fn floats(bytes: &[u8]) -> PyResult<Vec<f32>> {
    if bytes.len() % 4 != 0 {
        return Err(PyValueError::new_err("ear.audio.misaligned"));
    }
    if bytes.len() / 4 > MAX_UTTERANCE_SAMPLES {
        return Err(PyValueError::new_err("ear.audio.too_large"));
    }
    Ok(bytes
        .chunks_exact(4)
        .map(|c| {
            let v = f32::from_le_bytes([
                c.first().copied().unwrap_or(0),
                c.get(1).copied().unwrap_or(0),
                c.get(2).copied().unwrap_or(0),
                c.get(3).copied().unwrap_or(0),
            ]);
            if v.is_finite() { v } else { 0.0 }
        })
        .collect())
}

#[pyfunction]
#[pyo3(signature = (primary_score, secondary_score=None, prosody_match=0.8, doa_match=None, visual_present=None, is_media=false))]
fn ear_fuse_attribution(
    primary_score: f32,
    secondary_score: Option<f32>,
    prosody_match: f32,
    doa_match: Option<f32>,
    visual_present: Option<bool>,
    is_media: bool,
) -> (f32, &'static str, bool) {
    let res = fuse_attribution(&AttributionFusionInput {
        primary_score,
        secondary_score,
        prosody_match,
        doa_match,
        visual_present,
        is_media,
    });
    (res.confidence, res.tier, res.dual_agreed)
}

#[pyfunction]
#[pyo3(signature = (expected, heard, audio, noise_floor=0.004))]
fn ear_score_enrollment_step<'py>(
    py: Python<'py>,
    expected: &str,
    heard: &str,
    audio: &[u8],
    noise_floor: f32,
) -> PyResult<Bound<'py, PyDict>> {
    let samples = floats(audio)?;
    let res = py.detach(|| score_enrollment_step(expected, heard, &samples, noise_floor));
    let dict = PyDict::new(py);
    dict.set_item("passed", res.passed)?;
    dict.set_item("similarity", res.similarity)?;
    dict.set_item("snr_db", res.snr_db)?;
    dict.set_item("clip_ratio", res.clip_ratio)?;
    dict.set_item("reason", res.reason)?;
    dict.set_item("learned_pairs", res.learned_pairs)?;
    Ok(dict)
}

type CrdtTuple = (String, String, String, u32, u32, bool, f64);

#[pyfunction]
fn ear_merge_idiolect_crdt(local: Vec<CrdtTuple>, remote: Vec<CrdtTuple>) -> Vec<CrdtTuple> {
    let to_rows = |items: Vec<CrdtTuple>| -> Vec<CrdtIdiolectRow> {
        items
            .into_iter()
            .map(
                |(slug, spoken, canonical, confirmations, rejections, approved, updated_at)| {
                    CrdtIdiolectRow {
                        slug,
                        spoken,
                        canonical,
                        confirmations,
                        rejections,
                        approved,
                        updated_at,
                    }
                },
            )
            .collect()
    };
    merge_crdt_rows(&to_rows(local), &to_rows(remote))
        .into_iter()
        .map(|r| {
            (
                r.slug,
                r.spoken,
                r.canonical,
                r.confirmations,
                r.rejections,
                r.approved,
                r.updated_at,
            )
        })
        .collect()
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug, Default)]
pub struct RustMicTelemetry {
    inner: Mutex<MicTelemetry>,
}

#[pymethods]
impl RustMicTelemetry {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    #[pyo3(signature = (room, snr_db, agreement=None, guard_triggered=false))]
    fn observe(
        &self,
        room: &str,
        snr_db: f32,
        agreement: Option<f32>,
        guard_triggered: bool,
    ) -> PyResult<bool> {
        Ok(self.inner.lock().map_err(|_| lock_error())?.observe(
            room,
            snr_db,
            agreement,
            guard_triggered,
        ))
    }

    fn snapshot<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let guard = self.inner.lock().map_err(|_| lock_error())?;
        let out = PyList::empty(py);
        for item in guard.snapshot() {
            let row = PyDict::new(py);
            row.set_item("room", item.room)?;
            row.set_item("baseline_snr_db", item.baseline_snr_db)?;
            row.set_item("current_snr_db", item.current_snr_db)?;
            row.set_item("agreement_avg", item.agreement_avg)?;
            row.set_item("guard_triggers", item.guard_triggers)?;
            row.set_item("utterances", item.utterances)?;
            row.set_item("drift_alert", item.drift_alert)?;
            out.append(row)?;
        }
        Ok(out)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustMicTelemetry>()?;
    m.add_function(wrap_pyfunction!(ear_fuse_attribution, m)?)?;
    m.add_function(wrap_pyfunction!(ear_score_enrollment_step, m)?)?;
    m.add_function(wrap_pyfunction!(ear_merge_idiolect_crdt, m)?)?;
    Ok(())
}
