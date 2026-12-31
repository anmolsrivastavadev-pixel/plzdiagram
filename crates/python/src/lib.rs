mod catalog;
mod prompt;

use plzdiagram_core::{DiagramSpec, Issue};
use plzdiagram_domains::{
    electrical::{NominalStatus, nominal_operating_point},
    resolve_layout,
    schema::input_schema,
    validate, validate_draft, validate_edit,
};
use plzdiagram_export::{
    Canvas, DrawingOptions, ExportError, ExportFormat, ExportOptions, parse_color,
};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyBytes};
use serde_json::json;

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

/// Lay out and export a spec. The inner error lists what stops the drawing.
fn draw(
    spec: DiagramSpec,
    format: Option<&str>,
    options: &ExportOptions,
    drawing: DrawingOptions<'_>,
) -> PyResult<Result<Vec<u8>, Vec<Issue>>> {
    let format: ExportFormat = format
        .unwrap_or("svg")
        .parse()
        .map_err(PyValueError::new_err)?;
    let resolved = resolve_layout(&spec);
    drop(spec);
    let layout = match resolved {
        Ok(layout) => layout,
        Err(issues) => return Ok(Err(issues)),
    };
    match options.export_with_options(&layout, format, drawing) {
        Ok(bytes) => Ok(Ok(bytes)),
        Err(ExportError::Diagram(mut issue)) => {
            if let Some(path) = issue.path.strip_prefix("/spec/") {
                issue.path = format!("/{path}");
            }
            Ok(Err(vec![issue]))
        }
        Err(error) => Err(PyValueError::new_err(error.to_string())),
    }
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
        match draw(
            spec,
            format,
            &ExportOptions::default(),
            DrawingOptions::default(),
        )? {
            Ok(bytes) => return Ok((true, PyBytes::new(py, &bytes))),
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

/// Render with presentation options. Omitted options keep the Rust defaults.
#[pyfunction(signature = (
    data, format, *, width=None, height=None, scale=None, padding=None, background=None,
    show_title=false, caption=None, show_values=false, high_contrast=false, large_text=false
))]
#[allow(clippy::too_many_arguments)]
fn render_json<'py>(
    py: Python<'py>,
    data: &[u8],
    format: &str,
    width: Option<u32>,
    height: Option<u32>,
    scale: Option<f64>,
    padding: Option<f64>,
    background: Option<&str>,
    show_title: bool,
    caption: Option<&str>,
    show_values: bool,
    high_contrast: bool,
    large_text: bool,
) -> PyResult<(bool, Bound<'py, PyBytes>)> {
    let mut canvas = Canvas {
        width,
        height,
        ..Canvas::default()
    };
    canvas.scale = scale.unwrap_or(canvas.scale);
    canvas.padding = padding.unwrap_or(canvas.padding);
    match background {
        None => {}
        Some("transparent") => canvas.background = None,
        Some(color) => {
            canvas.background = Some(parse_color(color).ok_or_else(|| {
                PyValueError::new_err(format!(
                    "invalid background '{color}'. Use '#rrggbb' or 'transparent'."
                ))
            })?);
        }
    }
    let options = ExportOptions {
        canvas,
        ..ExportOptions::default()
    };
    let drawing = DrawingOptions {
        show_title,
        caption,
        high_contrast,
        large_text,
        show_measurements: show_values,
    };
    Ok(match draw(parse(data)?, Some(format), &options, drawing)? {
        Ok(bytes) => (true, PyBytes::new(py, &bytes)),
        Err(issues) => {
            let json = serde_json::to_vec(&issues).expect("issues serialize");
            (false, PyBytes::new(py, &json))
        }
    })
}

/// Nominal DC values by component ID.
#[pyfunction]
fn operating_point_json(data: &[u8]) -> PyResult<String> {
    let spec = parse(data)?;
    let point = nominal_operating_point(&spec);
    let status = match point.status {
        NominalStatus::Incomplete => "incomplete",
        NominalStatus::Short => "short",
        NominalStatus::Complete => "complete",
    };
    let parts: serde_json::Map<_, _> = point
        .parts
        .iter()
        .map(|part| {
            let values = json!({"voltage_v": part.voltage_v, "current_a": part.current_a});
            (spec.nodes[part.index].id.clone(), values)
        })
        .collect();
    Ok(json!({
        "status": status,
        "parts": parts,
        "wire_voltages": point.wire_voltages,
        "load_resistance_ohm": point.load_resistance_ohm,
    })
    .to_string())
}

#[pyfunction]
fn schema_json() -> PyResult<String> {
    serde_json::to_string(&input_schema()).map_err(|e| PyValueError::new_err(e.to_string()))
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
    m.add_function(wrap_pyfunction!(render_json, m)?)?;
    m.add_function(wrap_pyfunction!(operating_point_json, m)?)?;
    m.add_function(wrap_pyfunction!(schema_json, m)?)?;
    m.add_function(wrap_pyfunction!(validate_json, m)?)
}
