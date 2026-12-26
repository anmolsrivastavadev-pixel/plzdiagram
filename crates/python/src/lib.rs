use plzdiagram_core::DiagramSpec;
use plzdiagram_domains::{render_svg, validate, validate_edit};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyBytes};

type Diagnostic = (&'static str, String, String, String);

fn parse(data: &[u8]) -> PyResult<DiagramSpec> {
    serde_json::from_slice(data).map_err(|error| {
        let hint = if error.is_data() {
            "Check the field names and value types against spec.schema.json."
        } else {
            "Correct the JSON syntax at the reported line and column."
        };
        PyValueError::new_err(format!("{error}. {hint}"))
    })
}

#[pyfunction]
fn validate_json(text: &str) -> PyResult<Vec<Diagnostic>> {
    let spec = parse(text.as_bytes())?;
    Ok(validate(&spec)
        .into_iter()
        .map(|issue| (issue.code, issue.path, issue.message, issue.hint))
        .collect())
}

/// Keep CLI input and output as bytes across the Python boundary.
#[pyfunction(signature = (data, render, *, editing=false))]
fn process_json<'py>(
    py: Python<'py>,
    data: &[u8],
    render: bool,
    editing: bool,
) -> PyResult<(bool, Bound<'py, PyBytes>)> {
    let spec = parse(data)?;
    let issues = if render {
        match render_svg(&spec) {
            Ok(svg) => return Ok((true, PyBytes::new(py, &svg))),
            Err(issues) => issues,
        }
    } else if editing {
        validate_edit(&spec)
    } else {
        validate(&spec)
    };
    let json = serde_json::to_vec(&issues).expect("issues serialize");
    Ok((issues.is_empty(), PyBytes::new(py, &json)))
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(process_json, m)?)?;
    m.add_function(wrap_pyfunction!(validate_json, m)?)
}
