use std::path::{Component, Path};
use std::sync::Mutex;

use nuxiva_ear_core::{
    IsolatorConfig, IsolatorFrontend, MAX_UTTERANCE_SAMPLES, WB_BINS, WB_DEFAULT_LOOKAHEAD,
    WB_HOP, energy_drop_guard, snr_probe_mode,
};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

const MAX_ONNX_BYTES: u64 = 256 * 1024 * 1024;

fn lock_error() -> PyErr {
    PyRuntimeError::new_err("ear.isolator.poisoned")
}

fn floats(bytes: &[u8], limit: usize) -> PyResult<Vec<f32>> {
    if bytes.len() % 4 != 0 {
        return Err(PyValueError::new_err("ear.audio.misaligned"));
    }
    if bytes.len() / 4 > limit {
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

fn float_bytes<'py>(py: Python<'py>, values: &[f32]) -> Bound<'py, PyBytes> {
    let raw: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    PyBytes::new(py, &raw)
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug)]
pub struct RustIsolatorFrontend {
    inner: Mutex<IsolatorFrontend>,
}

#[pymethods]
impl RustIsolatorFrontend {
    #[new]
    #[pyo3(signature = (suppression_level=100.0, attenuation_limit_db=Some(18.0), input_gain_guard=true, lookahead_frames=WB_DEFAULT_LOOKAHEAD))]
    fn new(
        suppression_level: f32,
        attenuation_limit_db: Option<f32>,
        input_gain_guard: bool,
        lookahead_frames: usize,
    ) -> Self {
        let cfg = IsolatorConfig {
            suppression_level,
            attenuation_limit_db,
            input_gain_guard,
            lookahead_frames,
        };
        Self {
            inner: Mutex::new(IsolatorFrontend::new(cfg)),
        }
    }

    #[getter]
    fn algorithmic_delay_samples(&self) -> PyResult<usize> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .algorithmic_delay_samples())
    }

    #[getter]
    fn wet(&self) -> PyResult<f32> {
        Ok(self.inner.lock().map_err(|_| lock_error())?.wet())
    }

    fn reset(&self) -> PyResult<()> {
        self.inner.lock().map_err(|_| lock_error())?.reset();
        Ok(())
    }

    fn analyze_hop<'py>(
        &self,
        py: Python<'py>,
        frame: &[u8],
    ) -> PyResult<(Bound<'py, PyBytes>, Bound<'py, PyBytes>, bool, u64)> {
        let samples = floats(frame, WB_HOP)?;
        let analyzed = py
            .detach(|| {
                self.inner
                    .lock()
                    .ok()
                    .map(|mut f| f.analyze_hop(&samples))
            })
            .ok_or_else(lock_error)?;
        Ok((
            float_bytes(py, &analyzed.x_in_ri),
            float_bytes(py, &analyzed.x_apply_ri),
            analyzed.emit,
            analyzed.frame_pos,
        ))
    }

    fn synthesize_hop<'py>(
        &self,
        py: Python<'py>,
        delta_ri: &[u8],
        emit: bool,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let spec = floats(delta_ri, WB_BINS.saturating_mul(2))?;
        let out = py
            .detach(|| {
                self.inner
                    .lock()
                    .ok()
                    .map(|mut f| f.synthesize_hop(&spec, emit))
            })
            .ok_or_else(lock_error)?;
        Ok(float_bytes(py, &out))
    }
}

#[pyfunction]
#[pyo3(signature = (isolated, fallback, min_retention=0.18))]
fn ear_energy_drop_guard<'py>(
    py: Python<'py>,
    isolated: &[u8],
    fallback: &[u8],
    min_retention: f32,
) -> PyResult<(Bound<'py, PyBytes>, bool)> {
    let iso = floats(isolated, MAX_UTTERANCE_SAMPLES)?;
    let fb = floats(fallback, MAX_UTTERANCE_SAMPLES)?;
    let (out, triggered) = py.detach(|| energy_drop_guard(&iso, &fb, min_retention));
    Ok((float_bytes(py, &out), triggered))
}

#[pyfunction]
fn ear_snr_probe_mode(audio: &[u8], noise_rms: f32) -> PyResult<(&'static str, f32)> {
    let samples = floats(audio, MAX_UTTERANCE_SAMPLES)?;
    let (mode, snr_db) = snr_probe_mode(&samples, noise_rms);
    Ok((mode.code(), snr_db))
}

#[pyfunction]
#[pyo3(signature = (path, allowed_roots=None))]
fn ear_validate_onnx_path(path: &str, allowed_roots: Option<Vec<String>>) -> PyResult<String> {
    if path.is_empty() || path.contains('\0') {
        return Err(PyValueError::new_err("ear.isolator.path_invalid"));
    }
    let raw = Path::new(path);
    if raw
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(PyValueError::new_err("ear.isolator.path_traversal"));
    }
    let ext = raw
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if ext.as_deref() != Some("onnx") {
        return Err(PyValueError::new_err("ear.isolator.extension_invalid"));
    }
    let canonical = std::fs::canonicalize(raw)
        .map_err(|_| PyValueError::new_err("ear.isolator.path_missing"))?;
    let meta = std::fs::metadata(&canonical)
        .map_err(|_| PyValueError::new_err("ear.isolator.path_unreadable"))?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_ONNX_BYTES {
        return Err(PyValueError::new_err("ear.isolator.size_invalid"));
    }
    if let Some(roots) = allowed_roots {
        let mut allowed = false;
        for root in roots {
            if let Ok(canon_root) = std::fs::canonicalize(root) {
                if canonical.starts_with(&canon_root) {
                    allowed = true;
                    break;
                }
            }
        }
        if !allowed {
            return Err(PyValueError::new_err("ear.isolator.root_denied"));
        }
    }
    canonical
        .to_str()
        .map(ToOwned::to_owned)
        .ok_or_else(|| PyValueError::new_err("ear.isolator.path_utf8"))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustIsolatorFrontend>()?;
    m.add_function(wrap_pyfunction!(ear_energy_drop_guard, m)?)?;
    m.add_function(wrap_pyfunction!(ear_snr_probe_mode, m)?)?;
    m.add_function(wrap_pyfunction!(ear_validate_onnx_path, m)?)?;
    Ok(())
}
