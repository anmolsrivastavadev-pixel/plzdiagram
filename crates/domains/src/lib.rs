//! Reserved domains. A catalog and solver become available together.

pub mod electrical;
pub mod flowchart;
pub mod math;

pub struct Builtin {
    pub id: &'static str,
    pub engine: Option<&'static dyn plzdiagram_core::Domain>,
}

pub const BUILTINS: [Builtin; 3] = [flowchart::DOMAIN, electrical::DOMAIN, math::DOMAIN];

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
