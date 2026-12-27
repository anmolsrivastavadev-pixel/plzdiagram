mod geometry;
mod model;
mod validate;

pub use model::*;
pub use validate::{Issue, validate, validate_with_catalog};

pub trait Domain: Send + Sync {
    fn catalog(&self) -> &[Component];
    fn validate(&self, spec: &DiagramSpec) -> Vec<Issue>;
    fn layout(&self, spec: &DiagramSpec) -> Result<ResolvedLayout, Vec<Issue>>;
}

pub struct Component {
    pub kind: String,
    pub ports: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Svg,
    Png,
    LayoutJson,
    Pdf,
}

impl ExportFormat {
    pub fn infer(path: &std::path::Path) -> Option<Self> {
        path.extension()?.to_str()?.parse().ok()
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png => "png",
            Self::LayoutJson => "layout.json",
            Self::Pdf => "pdf",
        }
    }
}

impl std::str::FromStr for ExportFormat {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().as_str() {
            "svg" => Ok(Self::Svg),
            "png" => Ok(Self::Png),
            "json" | "layout.json" => Ok(Self::LayoutJson),
            "pdf" => Ok(Self::Pdf),
            _ => Err(format!(
                "unsupported format '{name}', use svg, png, json or pdf"
            )),
        }
    }
}

pub trait Exporter {
    type Error;
    fn export(&self, layout: &ResolvedLayout, format: ExportFormat)
    -> Result<Vec<u8>, Self::Error>;
}
