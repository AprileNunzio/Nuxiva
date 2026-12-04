use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

#[pyfunction]
pub fn meeting_apply(py: Python<'_>, state: &str, event: &str) -> PyResult<String> {
    let (state, event) = (state.to_owned(), event.to_owned());
    py.detach(move || nuxiva_meeting_core::apply(&state, &event))
        .map_err(|err| PyValueError::new_err(err.code()))
}

#[pyfunction]
pub fn meeting_next_turns(py: Python<'_>, state: &str) -> PyResult<String> {
    let state = state.to_owned();
    py.detach(move || nuxiva_meeting_core::next_turns(&state))
        .map_err(|err| PyValueError::new_err(err.code()))
}
