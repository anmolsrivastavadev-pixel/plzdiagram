//! Encode existing resolved layouts without computing or changing geometry.

use std::{
    fmt, fs,
    io::{self, Write},
    path::Path,
};

pub use plzdiagram_core::{ExportFormat, Exporter};
use plzdiagram_core::{Issue, ResolvedLayout};
pub use plzdiagram_domains::svg::{Canvas, DrawingOptions};
use plzdiagram_domains::{electrical, flowchart, math};
use resvg::{tiny_skia, usvg};
use same_file::Handle;

#[derive(Debug)]
pub enum ExportError {
    Diagram(Issue),
    Options(String),
    UnsupportedFormat,
    SameFile,
    Json(serde_json::Error),
    Svg(usvg::Error),
    Raster(String),
    Pdf(svg2pdf::ConversionError),
    Io(io::Error),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Diagram(issue) => write!(
                f,
                "{} at {}: {} {}",
                issue.code, issue.path, issue.message, issue.hint
            ),
            Self::Options(message) => write!(f, "invalid export options: {message}"),
            Self::UnsupportedFormat => f.write_str(
                "unsupported extension: use .svg, .png, .layout.json or .pdf, or set --format",
            ),
            Self::SameFile => {
                f.write_str("output points to the input file. Choose a different output path.")
            }
            Self::Json(e) => write!(f, "cannot serialize resolved layout: {e}"),
            Self::Svg(e) => write!(f, "cannot parse generated SVG: {e}"),
            Self::Raster(e) => write!(f, "cannot render PNG: {e}"),
            Self::Pdf(e) => write!(f, "cannot convert SVG to PDF: {e}"),
            Self::Io(e) => write!(f, "cannot write output: {e}"),
        }
    }
}

impl std::error::Error for ExportError {}

/// Parse a `#rrggbb` color.
pub fn parse_color(text: &str) -> Option<[u8; 3]> {
    let hex = text
        .strip_prefix('#')
        .filter(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))?;
    let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

#[derive(Default, Debug, Clone, Copy)]
pub struct ExportOptions {
    pub canvas: Canvas,
    pub pretty: bool,
    /// Extra margin on each side in PDF points, after scaling.
    pub pdf_margin: f64,
}

impl Exporter for ExportOptions {
    type Error = ExportError;

    fn export(
        &self,
        layout: &ResolvedLayout,
        format: ExportFormat,
    ) -> Result<Vec<u8>, ExportError> {
        self.export_with_options(layout, format, DrawingOptions::default())
    }
}

impl ExportOptions {
    /// Apply presentation settings to SVG, PNG or PDF without changing the spec.
    pub fn export_with_options(
        &self,
        layout: &ResolvedLayout,
        format: ExportFormat,
        options: DrawingOptions<'_>,
    ) -> Result<Vec<u8>, ExportError> {
        if format != ExportFormat::Pdf && self.pdf_margin != 0.0 {
            return Err(ExportError::Options("use --margin only with PDF".into()));
        }
        if format == ExportFormat::LayoutJson {
            if self.canvas != Canvas::default() || options != DrawingOptions::default() {
                return Err(ExportError::Options(
                    "layout JSON preserves geometry. Remove drawing options.".into(),
                ));
            }
            layout.check_geometry().map_err(ExportError::Diagram)?;
            return if self.pretty {
                serde_json::to_vec_pretty(layout)
            } else {
                serde_json::to_vec(layout)
            }
            .map_err(ExportError::Json);
        }
        if self.pretty {
            return Err(ExportError::Options(
                "use --pretty only with layout JSON".into(),
            ));
        }
        let svg = match layout.spec.domain.as_str() {
            domain if domain == electrical::DOMAIN.id => electrical::svg::draw_with_options(
                layout,
                &self.canvas,
                self.pdf_margin * 96.0 / 72.0,
                options,
            ),
            domain if domain == flowchart::DOMAIN.id => flowchart::svg::draw_with_options(
                layout,
                &self.canvas,
                self.pdf_margin * 96.0 / 72.0,
                options,
            ),
            domain if domain == math::DOMAIN.id => math::svg::draw_with_options(
                layout,
                &self.canvas,
                self.pdf_margin * 96.0 / 72.0,
                options,
            ),
            domain => {
                return Err(ExportError::Diagram(Issue {
                    code: "unsupported_domain",
                    path: "/spec/domain".into(),
                    message: format!("No drawing renderer for '{domain}'."),
                    hint:
                        "Export resolved JSON or select the electrical, flowchart or math domain."
                            .into(),
                }));
            }
        }
        .map_err(|issue| {
            if issue.code == "invalid_option" {
                ExportError::Options(format!("{}: {}", issue.path, issue.hint))
            } else {
                ExportError::Diagram(issue)
            }
        })?;
        if format == ExportFormat::Svg {
            return Ok(svg.into_bytes());
        }
        let tree = parse(&svg)?;
        if format == ExportFormat::Png {
            return png(&tree);
        }
        if tree.size().width().max(tree.size().height()) > 19_200.0 {
            return Err(ExportError::Options(
                "PDF pages cannot exceed 14400 points per side. Reduce the scale or margin.".into(),
            ));
        }
        // Outlines keep labels vector and independent of the reader's installed fonts.
        let conversion = svg2pdf::ConversionOptions {
            embed_text: false,
            ..Default::default()
        };
        svg2pdf::to_pdf(&tree, conversion, svg2pdf::PageOptions { dpi: 96.0 })
            .map_err(ExportError::Pdf)
    }
}

fn parse(svg: &str) -> Result<usvg::Tree, ExportError> {
    let mut options = usvg::Options::default();
    let db = options.fontdb_mut();
    db.load_font_data(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
    let family = db
        .faces()
        .find_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .ok_or_else(|| ExportError::Options("cannot load embedded Ubuntu Light font".into()))?;
    db.set_sans_serif_family(family);
    usvg::Tree::from_str(svg, &options).map_err(ExportError::Svg)
}

fn png(tree: &usvg::Tree) -> Result<Vec<u8>, ExportError> {
    let size = tree.size().to_int_size();
    let (w, h) = (size.width(), size.height());
    // Bound the RGBA canvas even when the compressed output would be small.
    if w.max(h) > 16_384 || u64::from(w) * u64::from(h) > 32_000_000 {
        return Err(ExportError::Raster(format!(
            "{w}x{h} exceeds 16384 per side or 32000000 pixels. Reduce width, height or scale."
        )));
    }
    let mut pixels = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| ExportError::Raster(format!("cannot allocate {w}x{h} canvas")))?;
    resvg::render(tree, tiny_skia::Transform::identity(), &mut pixels.as_mut());
    encode_png(pixels).map_err(|e| ExportError::Raster(e.to_string()))
}

fn encode_png(pixels: tiny_skia::Pixmap) -> Result<Vec<u8>, png::EncodingError> {
    let (width, height) = (pixels.width(), pixels.height());
    // PNG needs straight alpha. Consume the pixmap so we can convert in place
    // without cloning a full canvas or invalidating a live premultiplied pixel.
    let mut rgba = pixels.take();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        if pixel[3] != 255 && pixel[3] != 0 {
            let color: tiny_skia::PremultipliedColorU8 = bytemuck::cast(*pixel);
            let straight = color.demultiply();
            *pixel = [
                straight.red(),
                straight.green(),
                straight.blue(),
                straight.alpha(),
            ];
        }
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&rgba)?;
    }
    Ok(bytes)
}

impl ExportOptions {
    /// Infer the format unless explicitly selected. Supply the open spec handle
    /// when rendering from a file to reject aliases, including hard links.
    pub fn write_file(
        &self,
        layout: &ResolvedLayout,
        path: &Path,
        format: Option<ExportFormat>,
        source: Option<&Handle>,
    ) -> Result<(), ExportError> {
        let format = format
            .or_else(|| ExportFormat::infer(path))
            .ok_or(ExportError::UnsupportedFormat)?;
        let bytes = self.export(layout, format)?;
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;

        let builder = &mut tempfile::Builder::new();
        #[cfg(unix)]
        let mut existing_mode = None;
        match fs::symlink_metadata(path) {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.permissions().readonly() {
                    return Err(ExportError::Io(io::Error::other(
                        "choose a writable regular file, not a directory, link or read-only file",
                    )));
                }
                if let Some(input) = source
                    && input == &Handle::from_path(path).map_err(ExportError::Io)?
                {
                    return Err(ExportError::SameFile);
                }
                #[cfg(unix)]
                {
                    // Keep ordinary access bits, excluding setuid, setgid and sticky.
                    existing_mode = Some(metadata.permissions().mode() & 0o777);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // Let the OS apply the caller's umask just as for File::create.
                #[cfg(unix)]
                builder.permissions(fs::Permissions::from_mode(0o666));
            }
            Err(e) => return Err(ExportError::Io(e)),
        }
        let dir = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut tmp = builder.tempfile_in(dir).map_err(ExportError::Io)?;
        tmp.write_all(&bytes).map_err(ExportError::Io)?;
        #[cfg(unix)]
        if let Some(mode) = existing_mode {
            tmp.as_file()
                .set_permissions(fs::Permissions::from_mode(mode))
                .map_err(ExportError::Io)?;
        }
        tmp.as_file().sync_all().map_err(ExportError::Io)?;
        tmp.persist(path).map_err(|e| ExportError::Io(e.error))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_place_png_matches_pixmap_encoding_for_every_alpha() {
        let mut pixels = tiny_skia::Pixmap::new(256, 256).unwrap();
        for (i, pixel) in pixels.pixels_mut().iter_mut().enumerate() {
            let value = i as u8;
            let alpha = (i >> 8) as u8;
            *pixel = tiny_skia::ColorU8::from_rgba(value, 255 - value, 137, alpha).premultiply();
        }
        let expected = pixels.encode_png().unwrap();
        assert_eq!(encode_png(pixels).unwrap(), expected);
    }
}
