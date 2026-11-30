use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

const MAX_PAYLOAD_BYTES: usize = ::cite_check::MAX_SOURCES * ::cite_check::MAX_SOURCE_BYTES;

#[pyfunction]
#[pyo3(name = "cite_check")]
fn check_citations(py: Python<'_>, answer: &str, sources_json: &str) -> PyResult<String> {
    if answer.len() > ::cite_check::MAX_ANSWER_BYTES || sources_json.len() > MAX_PAYLOAD_BYTES {
        return Err(PyValueError::new_err("cite.too_large"));
    }
    let sources: Vec<String> =
        serde_json::from_str(sources_json).map_err(|_| PyValueError::new_err("cite.invalid"))?;
    if sources.len() > ::cite_check::MAX_SOURCES {
        return Err(PyValueError::new_err("cite.too_many_sources"));
    }
    let report = py.detach(|| {
        let refs: Vec<&str> = sources.iter().map(String::as_str).collect();
        ::cite_check::check(answer, &refs)
    });
    serde_json::to_string(&report).map_err(|_| PyValueError::new_err("cite.encode"))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(check_citations, m)?)?;
    Ok(())
}
