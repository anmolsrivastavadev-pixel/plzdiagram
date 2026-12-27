#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Native dialogs around `plzdiagram_export::Document`. Paths stay on this side of the webview.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use plzdiagram_export::{Document, ExportFormat};
use serde_json::{Value, json};
use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// The chosen file, and its drawing unless the file has problems.
#[derive(Clone)]
struct Current {
    path: PathBuf,
    document: Option<Arc<Document>>,
}

type Session = Mutex<Option<Current>>;

fn load(path: PathBuf, session: &Session) -> Value {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (view, document) = match Document::open(&path) {
        Ok(document) => (
            json!({ "name": name, "svg": document.svg, "layout": document.layout }),
            Some(Arc::new(document)),
        ),
        Err(issues) => (json!({ "name": name, "issues": issues }), None),
    };
    *session.lock().unwrap() = Some(Current { path, document });
    view
}

/// Returns null when the picker is cancelled, leaving the open file as it was.
#[tauri::command(async)]
fn open(window: WebviewWindow, session: State<Session>) -> Option<Value> {
    let mut dialog = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Open a circuit")
        .add_filter("JSON diagram", &["json"]);
    if let Some(folder) = session
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|c| c.path.parent())
    {
        dialog = dialog.set_directory(folder);
    }
    let picked = dialog.blocking_pick_file()?;
    Some(load(picked.into_path().ok()?, &session))
}

/// Read the chosen file again, for example after fixing it. Null before the first open.
#[tauri::command(async)]
fn reload(session: State<Session>) -> Option<Value> {
    let path = session.lock().unwrap().as_ref()?.path.clone();
    Some(load(path, &session))
}

/// Returns where the drawing was saved, or null when the dialog is cancelled.
#[tauri::command(async)]
fn export(
    format: &str,
    window: WebviewWindow,
    session: State<Session>,
) -> Result<Option<String>, String> {
    let format: ExportFormat = format.parse()?;
    let current = session.lock().unwrap().clone();
    let Some(Current {
        path,
        document: Some(document),
    }) = current
    else {
        return Err("Open a circuit before exporting.".into());
    };
    let extension = format.extension();
    let picked = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title(format!("Export {}", extension.to_uppercase()))
        .add_filter(extension.to_uppercase(), &[extension])
        .set_directory(path.parent().unwrap_or(Path::new(".")))
        .set_file_name(
            path.with_extension(extension)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
        )
        .blocking_save_file();
    let Some(picked) = picked else {
        return Ok(None);
    };
    let picked = picked.into_path().map_err(|error| error.to_string())?;
    match document.save(&picked, format) {
        Ok(saved) => Ok(Some(saved.display().to_string())),
        Err(error) => Err(error.to_string()),
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Session::default())
        .invoke_handler(tauri::generate_handler![open, reload, export])
        .run(tauri::generate_context!())
        .expect("could not start plzdiagram");
}
