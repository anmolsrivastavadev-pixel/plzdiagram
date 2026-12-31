mod catalog;
mod prompt;

use plzdiagram_core::DiagramSpec;
use plzdiagram_domains::{resolve_layout, validate, validate_draft, validate_edit};
use plzdiagram_export::{ExportError, ExportFormat, ExportOptions, Exporter};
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
#[pyfunction(signature = (data, render, format=None, *, editing=false, draft=false))]
fn process_json<'py>(
    py: Python<'py>,
    data: &[u8],
    render: bool,
    format: Option<&str>,
    editing: bool,
    draft: bool,
) -> PyResult<(bool, Bound<'py, PyBytes>)> {
    let spec = parse(data)?;
    let issues = if render {
        let format: ExportFormat = format
            .unwrap_or("svg")
            .parse()
            .map_err(PyValueError::new_err)?;
        let resolved = resolve_layout(&spec);
        drop(spec);
        match resolved {
            Ok(layout) => match ExportOptions::default().export(&layout, format) {
                Ok(bytes) => return Ok((true, PyBytes::new(py, &bytes))),
                Err(ExportError::Diagram(mut issue)) => {
                    if let Some(path) = issue.path.strip_prefix("/spec/") {
                        issue.path = format!("/{path}");
                    }
                    vec![issue]
                }
                Err(error) => return Err(PyValueError::new_err(error.to_string())),
            },
            Err(issues) => issues,
        }
    } else if editing {
        validate_edit(&spec)
    } else if draft {
        validate_draft(&spec)
    } else {
        validate(&spec)
    };
    let json = serde_json::to_vec(&issues).expect("issues serialize");
    Ok((issues.is_empty(), PyBytes::new(py, &json)))
}

#[pyfunction]
fn catalog_json() -> PyResult<String> {
    serde_json::to_string(&catalog::entries()).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
fn prompt_json<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyBytes>> {
    let spec = prompt::parse(text).map_err(PyValueError::new_err)?;
    Ok(PyBytes::new(py, &spec))
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(prompt_json, m)?)?;
    m.add_function(wrap_pyfunction!(catalog_json, m)?)?;
    m.add_function(wrap_pyfunction!(process_json, m)?)?;
    m.add_function(wrap_pyfunction!(validate_json, m)?)
}
