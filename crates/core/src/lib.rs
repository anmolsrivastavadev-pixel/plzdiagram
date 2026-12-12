//! Contracts shared by the Python and desktop front ends.

mod model;
mod validate;

pub use model::*;
pub use validate::{Issue, validate, validate_with_catalog};

/// Each built-in domain supplies its own catalog, constraints, and layout engine.
pub trait Domain: Send + Sync {
    fn catalog(&self) -> &[Component];
    fn validate(&self, spec: &DiagramSpec) -> Vec<Issue>;
    fn layout(&self, spec: &DiagramSpec) -> Result<ResolvedLayout, Vec<Issue>>;
}

pub struct Component {
    pub kind: String,
    pub ports: Vec<String>,
}

pub enum ExportFormat {
    Svg,
    Png,
}

pub trait Exporter {
    type Error;
    fn export(&self, layout: &ResolvedLayout, format: ExportFormat)
    -> Result<Vec<u8>, Self::Error>;
}
