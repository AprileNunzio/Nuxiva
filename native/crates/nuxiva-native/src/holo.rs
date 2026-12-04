use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

#[pyfunction]
pub fn holo_prepare(py: Python<'_>, raw: &str) -> PyResult<String> {
    let owned = raw.to_owned();
    py.detach(move || nuxiva_holo_core::prepare(&owned))
        .map_err(|err| PyValueError::new_err(err.code()))
}

#[pyfunction]
pub fn holo_dna(py: Python<'_>, sequence: &str) -> PyResult<String> {
    let owned = sequence.to_owned();
    py.detach(move || nuxiva_holo_core::dna::generate(&owned))
        .map_err(|err| PyValueError::new_err(err.code()))
}

#[pyfunction]
pub fn holo_inspect_glb(py: Python<'_>, data: &[u8]) -> PyResult<String> {
    let owned = data.to_vec();
    py.detach(move || nuxiva_holo_core::glb::inspect_json(&owned))
        .map_err(|err| PyValueError::new_err(err.code()))
}

#[pyfunction]
pub fn holo_molecule(py: Python<'_>, kind: &str, text: &str, title: &str) -> PyResult<String> {
    let (kind, text, title) = (kind.to_owned(), text.to_owned(), title.to_owned());
    py.detach(move || nuxiva_holo_core::molecule::generate(&kind, &text, &title))
        .map_err(|err| PyValueError::new_err(err.code()))
}

#[pyfunction]
pub fn holo_bom(py: Python<'_>, scene: &str, extent_mm: f64) -> PyResult<String> {
    let scene = scene.to_owned();
    py.detach(move || nuxiva_holo_core::bom::build(&scene, extent_mm))
        .map_err(|err| PyValueError::new_err(err.code()))
}

#[pyfunction]
pub fn holo_export_3mf<'py>(
    py: Python<'py>,
    scene: &str,
    extent_mm: f64,
    include_hypothesis: bool,
) -> PyResult<(Bound<'py, pyo3::types::PyBytes>, String)> {
    let scene = scene.to_owned();
    let out = py
        .detach(move || nuxiva_holo_core::print::export(&scene, extent_mm, include_hypothesis))
        .map_err(|err| PyValueError::new_err(err.code()))?;
    Ok((pyo3::types::PyBytes::new(py, &out.bytes), out.report))
}

#[pyfunction]
pub fn holo_export_step<'py>(
    py: Python<'py>,
    scene: &str,
    extent_mm: f64,
    include_hypothesis: bool,
) -> PyResult<(Bound<'py, pyo3::types::PyBytes>, String)> {
    let scene = scene.to_owned();
    let out = py
        .detach(move || nuxiva_holo_core::print::export_step(&scene, extent_mm, include_hypothesis))
        .map_err(|err| PyValueError::new_err(err.code()))?;
    Ok((pyo3::types::PyBytes::new(py, &out.bytes), out.report))
}
