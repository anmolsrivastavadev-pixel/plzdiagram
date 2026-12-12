use plzdiagram_core::DiagramSpec;
use plzdiagram_domains::validate;
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyfunction]
fn validate_json(text: &str) -> PyResult<Vec<(&'static str, String, String)>> {
    let spec: DiagramSpec =
        serde_json::from_str(text).map_err(|error| PyValueError::new_err(error.to_string()))?;
    Ok(validate(&spec)
        .into_iter()
        .map(|issue| (issue.code, issue.path, issue.message))
        .collect())
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(validate_json, m)?)
}
