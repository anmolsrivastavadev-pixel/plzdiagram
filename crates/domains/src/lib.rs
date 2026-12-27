use plzdiagram_core::{DiagramSpec, Domain, Issue, ResolvedLayout};

pub mod electrical;
pub mod flowchart;
pub mod math;
pub mod svg;

pub struct Builtin {
    pub id: &'static str,
    pub engine: Option<&'static dyn Domain>,
}

pub const BUILTINS: [Builtin; 3] = [flowchart::DOMAIN, electrical::DOMAIN, math::DOMAIN];

fn engine(domain: &str) -> Option<&'static dyn Domain> {
    BUILTINS.iter().find(|builtin| builtin.id == domain)?.engine
}

/// Validate and lay out a spec with its registered engine.
pub fn resolve(spec: &DiagramSpec) -> Result<ResolvedLayout, Vec<Issue>> {
    let Some(engine) = engine(&spec.domain) else {
        let id = electrical::DOMAIN.id;
        return Err(vec![Issue {
            code: "unsupported_domain",
            path: "/domain".into(),
            message: format!("render draws '{id}' diagrams only, not '{}'.", spec.domain),
            hint: format!("Set /domain to '{id}' or use a domain that has a renderer."),
        }]);
    };
    engine.layout(spec)
}

/// Render a spec using the built-in layout and report paths relative to the input.
pub fn render_svg(spec: &DiagramSpec) -> Result<Vec<u8>, Vec<Issue>> {
    draw_svg(&resolve(spec)?)
}

/// Draw a resolved spec and report paths relative to the input.
pub fn draw_svg(layout: &ResolvedLayout) -> Result<Vec<u8>, Vec<Issue>> {
    use plzdiagram_core::{ExportFormat, Exporter};

    electrical::svg::SvgExporter
        .export(layout, ExportFormat::Svg)
        .map_err(|mut issue| {
            if let Some(path) = issue.path.strip_prefix("/spec/") {
                issue.path = format!("/{path}");
            }
            vec![issue]
        })
}

/// Check a specification against its built-in port definitions, if available.
pub fn validate(spec: &DiagramSpec) -> Vec<Issue> {
    match engine(&spec.domain) {
        Some(engine) => engine.validate(spec),
        None => plzdiagram_core::validate(spec),
    }
}

/// A meter can be saved between adding it and connecting its second lead.
pub fn validate_edit(spec: &DiagramSpec) -> Vec<Issue> {
    let mut issues = validate(spec);
    issues.retain(|issue| issue.code != "unconnected_meter");
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_electrical_domain_has_an_engine() {
        assert_eq!(
            BUILTINS.map(|domain| domain.id),
            ["flowchart", "electrical", "math"]
        );
        for domain in BUILTINS {
            assert_eq!(domain.engine.is_some(), domain.id == "electrical");
        }
        let kinds = engine("electrical").unwrap().catalog().iter();
        assert!(kinds.map(|part| &part.kind).any(|kind| kind == "battery"));
    }

    #[test]
    fn resolve_uses_the_registered_engine_and_rejects_other_domains() {
        let mut spec: DiagramSpec = serde_json::from_str(include_str!(
            "../../../examples/electrical/series-loop.json"
        ))
        .unwrap();
        assert!(resolve(&spec).is_ok());
        for domain in ["flowchart", "math", "chemistry"] {
            spec.domain = domain.into();
            let issues = resolve(&spec).unwrap_err();
            assert_eq!(
                (issues[0].code, issues[0].path.as_str()),
                ("unsupported_domain", "/domain")
            );
        }
    }
}
