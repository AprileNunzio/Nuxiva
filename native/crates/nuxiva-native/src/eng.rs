use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

#[pyfunction]
pub fn eng_evaluate(py: Python<'_>, raw: &str) -> PyResult<String> {
    let owned = raw.to_owned();
    py.detach(move || nuxiva_eng_core::evaluate(&owned))
        .map_err(|err| PyValueError::new_err(err.code()))
}

#[pyfunction]
pub fn eng_export_kicad(py: Python<'_>, raw: &str) -> PyResult<(String, String)> {
    let owned = raw.to_owned();
    let board = py
        .detach(move || nuxiva_eng_core::kicad::build(&owned))
        .map_err(|err| PyValueError::new_err(err.code()))?;
    Ok((board.file, board.report))
}
