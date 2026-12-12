use std::collections::BTreeSet;

use serde::Serialize;

use crate::DiagramSpec;

#[derive(Debug, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub path: String,
    pub message: String,
}

pub fn validate(spec: &DiagramSpec) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut seen = BTreeSet::new();

    for (index, node) in spec.nodes.iter().enumerate() {
        if !seen.insert(node.id.as_str()) {
            issues.push(Issue {
                code: "duplicate_id",
                path: format!("/nodes/{index}/id"),
                message: format!("duplicate id '{}'", node.id),
            });
        }
    }

    for (index, edge) in spec.edges.iter().enumerate() {
        for (field, endpoint) in [("from", &edge.from), ("to", &edge.to)] {
            let id = endpoint.split('.').next().unwrap_or_default();
            if !seen.contains(id) {
                issues.push(Issue {
                    code: "unknown_node",
                    path: format!("/edges/{index}/{field}"),
                    message: format!("'{endpoint}' points to unknown node '{id}'"),
                });
            }
        }
    }
    issues
}
