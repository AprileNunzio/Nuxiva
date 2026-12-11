use capability_registry::{Lexicon, RegistryError};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn search_error(error: &RegistryError) -> PyErr {
    PyValueError::new_err(format!("tools.rank.{error}"))
}

#[pyfunction]
#[allow(clippy::needless_pass_by_value)]
fn tools_rank(
    py: Python<'_>,
    query: String,
    entries: Vec<(String, String)>,
    limit: usize,
) -> PyResult<Vec<(String, f64)>> {
    py.detach(|| {
        Lexicon::build(&entries)
            .and_then(|lexicon| lexicon.rank(&query, limit))
            .map(|hits| hits.into_iter().map(|hit| (hit.id, hit.score)).collect())
    })
    .map_err(|error| search_error(&error))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(tools_rank, m)?)
}
