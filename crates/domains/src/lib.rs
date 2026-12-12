//! Built-in validation is available independently of layout engines.

pub mod electrical;
pub mod flowchart;
pub mod math;

pub struct Builtin {
    pub id: &'static str,
    pub engine: Option<&'static dyn plzdiagram_core::Domain>,
}

pub const BUILTINS: [Builtin; 3] = [flowchart::DOMAIN, electrical::DOMAIN, math::DOMAIN];

/// Run common validation first so every front end reports the same issues.
pub fn validate(spec: &plzdiagram_core::DiagramSpec) -> Vec<plzdiagram_core::Issue> {
    let mut issues = plzdiagram_core::validate(spec);
    if spec.domain == electrical::DOMAIN.id {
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
