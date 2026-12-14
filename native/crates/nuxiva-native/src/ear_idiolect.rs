use std::sync::Mutex;

use nuxiva_ear_core::{IdiolectBook, phonetic_norm};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

fn lock_error() -> PyErr {
    PyRuntimeError::new_err("ear.idiolect.poisoned")
}

#[pyclass(module = "nuxiva_native", frozen)]
#[derive(Debug, Default)]
pub struct RustIdiolectBook {
    inner: Mutex<IdiolectBook>,
}

#[pymethods]
impl RustIdiolectBook {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    #[pyo3(signature = (slug, spoken, canonical, source="manual", approved=false, now=0.0))]
    fn observe(
        &self,
        slug: &str,
        spoken: &str,
        canonical: &str,
        source: &str,
        approved: bool,
        now: f64,
    ) -> PyResult<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .observe(slug, spoken, canonical, source, approved, now))
    }

    #[pyo3(signature = (slug, words, duration_s, lang=None, now=0.0))]
    fn observe_prosody(
        &self,
        slug: &str,
        words: u32,
        duration_s: f32,
        lang: Option<&str>,
        now: f64,
    ) -> PyResult<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .observe_prosody(slug, words, duration_s, lang, now))
    }

    fn detect_repair(
        &self,
        slug: &str,
        prev_text: &str,
        prev_ts: f64,
        curr_text: &str,
        curr_ts: f64,
    ) -> PyResult<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .detect_repair(slug, prev_text, prev_ts, curr_text, curr_ts))
    }

    fn apply(&self, slug: &str, text: &str, now: f64) -> PyResult<(String, Vec<(String, String)>)> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .apply(slug, text, now))
    }

    fn end_silence(&self, slug: &str, now: f64) -> PyResult<f32> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .end_silence(slug, now))
    }

    #[pyo3(signature = (slug, limit=24, now=0.0))]
    fn hotwords(&self, slug: &str, limit: usize, now: f64) -> PyResult<Vec<String>> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .hotwords(slug, limit, now))
    }

    fn approve(&self, slug: &str, spoken: &str, now: f64) -> PyResult<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .approve(slug, spoken, now))
    }

    fn reject(&self, slug: &str, spoken: &str, now: f64) -> PyResult<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .reject(slug, spoken, now))
    }

    fn remove(&self, slug: &str, spoken: &str) -> PyResult<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .remove(slug, spoken))
    }

    fn delete_profile(&self, slug: &str) -> PyResult<bool> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .delete_profile(slug))
    }

    fn prune_expired(&self, now: f64) -> PyResult<usize> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| lock_error())?
            .prune_expired(now))
    }

    fn snapshot<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let guard = self.inner.lock().map_err(|_| lock_error())?;
        let out = PyList::empty(py);
        for profile in guard.profiles().values() {
            let item = PyDict::new(py);
            item.set_item("slug", &profile.slug)?;
            item.set_item("is_guest", profile.is_guest)?;
            item.set_item("expires_at", profile.expires_at)?;
            let prosody = PyDict::new(py);
            prosody.set_item("words_per_sec", profile.prosody.words_per_sec)?;
            prosody.set_item("avg_pause_s", profile.prosody.avg_pause_s)?;
            prosody.set_item("end_silence_s", profile.prosody.recommended_end_silence_s())?;
            prosody.set_item("samples", profile.prosody.samples)?;
            prosody.set_item("dominant_lang", profile.prosody.dominant_lang.as_deref())?;
            item.set_item("prosody", prosody)?;
            let entries = PyList::empty(py);
            for entry in &profile.entries {
                let row = PyDict::new(py);
                row.set_item("spoken", &entry.spoken)?;
                row.set_item("canonical", &entry.canonical)?;
                row.set_item("confirmations", entry.confirmations)?;
                row.set_item("rejections", entry.rejections)?;
                row.set_item("confidence", entry.confidence)?;
                row.set_item("approved", entry.approved)?;
                row.set_item("active", entry.is_active())?;
                row.set_item("source", &entry.source)?;
                row.set_item("updated_at", entry.updated_at)?;
                entries.append(row)?;
            }
            item.set_item("entries", entries)?;
            out.append(item)?;
        }
        Ok(out)
    }
}

#[pyfunction]
fn ear_phonetic_norm(text: &str) -> String {
    phonetic_norm(text)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RustIdiolectBook>()?;
    m.add_function(wrap_pyfunction!(ear_phonetic_norm, m)?)?;
    Ok(())
}
