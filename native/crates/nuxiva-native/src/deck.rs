use deck_core::{DeckError, decide_json};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn fail(error: DeckError) -> PyErr {
    PyValueError::new_err(error.code())
}

#[pyfunction]
fn deck_decide(py: Python<'_>, request_json: &str, config_json: &str) -> PyResult<String> {
    py.detach(|| decide_json(request_json, config_json))
        .map_err(fail)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(deck_decide, m)?)?;
    Ok(())
}
