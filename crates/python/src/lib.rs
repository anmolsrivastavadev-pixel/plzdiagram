use plzdiagram_core::DiagramSpec;
use plzdiagram_domains::validate;
use pyo3::{exceptions::PyValueError, prelude::*};

type Diagnostic = (&'static str, String, String, String);

#[pyfunction]
fn validate_json(text: &str) -> PyResult<Vec<Diagnostic>> {
    let spec: DiagramSpec = serde_json::from_str(text).map_err(|error| {
        let hint = if error.is_data() {
            "Check the field names and value types against spec.schema.json."
        } else {
            "Correct the JSON syntax at the reported line and column."
        };
        PyValueError::new_err(format!("{error}. {hint}"))
    })?;
    Ok(validate(&spec)
        .into_iter()
        .map(|issue| (issue.code, issue.path, issue.message, issue.hint))
        .collect())
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(validate_json, m)?)
}
