//! Built-in domain catalogs and engines.

use plzdiagram_core::{DiagramSpec, Issue, validate_with_catalog};

pub mod electrical;
pub mod flowchart;
pub mod math;

pub struct Builtin {
    pub id: &'static str,
    pub engine: Option<&'static dyn plzdiagram_core::Domain>,
}

pub const BUILTINS: [Builtin; 3] = [flowchart::DOMAIN, electrical::DOMAIN, math::DOMAIN];

/// Check a specification against its built-in port definitions, if available.
pub fn validate(spec: &DiagramSpec) -> Vec<Issue> {
    let catalog = (spec.domain == electrical::DOMAIN.id).then(|| electrical::CATALOG.as_slice());
    let mut issues = validate_with_catalog(spec, catalog);
    if catalog.is_some() {
        electrical::validate(spec, &mut issues);
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planned_domains_are_distinct_and_have_no_engine_yet() {
        assert_eq!(
            BUILTINS.map(|domain| domain.id),
            ["flowchart", "electrical", "math"]
        );
        assert!(BUILTINS.iter().all(|domain| domain.engine.is_none()));
    }
}
