use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

#[pyfunction]
pub fn mech_evaluate(py: Python<'_>, raw: &str) -> PyResult<String> {
    let owned = raw.to_owned();
    py.detach(move || nuxiva_mech_core::evaluate(&owned))
        .map_err(|err| PyValueError::new_err(err.code()))
}
