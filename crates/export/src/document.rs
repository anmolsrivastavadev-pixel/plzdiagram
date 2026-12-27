//! Open a spec file for viewing, then save its drawing without touching the input.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

use plzdiagram_core::{DiagramSpec, ExportFormat, Issue, ResolvedLayout};
use plzdiagram_domains::{draw_svg, resolve};
use same_file::Handle;

use crate::{ExportError, ExportOptions};

/// A spec that has been read, laid out and drawn.
pub struct Document {
    path: PathBuf,
    pub layout: ResolvedLayout,
    /// The same bytes as `render_svg`.
    pub svg: String,
}

impl Document {
    /// Read and draw a spec. File and JSON problems use the root path "".
    pub fn open(path: &Path) -> Result<Self, Vec<Issue>> {
        let json = fs::read(path).map_err(|error| {
            vec![Issue {
                code: "unreadable_file",
                path: String::new(),
                message: format!("Cannot read the file: {error}."),
                hint: "Check that it still exists and that you have permission to read it.".into(),
            }]
        })?;
        let spec = DiagramSpec::parse(&json).map_err(|issue| vec![issue])?;
        let layout = resolve(&spec)?;
        let svg = String::from_utf8(draw_svg(&layout)?).expect("SVG is built from strings");
        Ok(Self {
            path: path.into(),
            layout,
            svg,
        })
    }

    /// Save the whole drawing and return where it went. A name without the format's
    /// extension gets one, but then may not replace a file nobody agreed to replace.
    pub fn save(&self, path: &Path, format: ExportFormat) -> Result<PathBuf, ExportError> {
        let mut path = path.to_owned();
        if ExportFormat::infer(&path) != Some(format) {
            let mut name = OsString::from(path);
            name.push(format!(".{}", format.extension()));
            path = name.into();
            if fs::symlink_metadata(&path).is_ok() {
                return Err(ExportError::Io(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!(
                        "{} already exists. Choose that name to replace it.",
                        path.display()
                    ),
                )));
            }
        }
        // Look the input up again, since editors replace files when saving.
        let input = match Handle::from_path(&self.path) {
            Ok(handle) => Some(handle),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(ExportError::Io(error)),
        };
        ExportOptions::default().write_file(&self.layout, &path, Some(format), input.as_ref())?;
        Ok(path)
    }
}
