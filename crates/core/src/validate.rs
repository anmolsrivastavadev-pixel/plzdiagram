use std::collections::BTreeMap;

use serde::Serialize;

use crate::{Component, DiagramSpec};

#[derive(Debug, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub path: String,
    pub message: String,
    pub hint: String,
}

impl DiagramSpec {
    /// Parse JSON text, reporting bad syntax or fields the same way as any other problem.
    pub fn parse(json: &[u8]) -> Result<Self, Issue> {
        serde_json::from_slice(json).map_err(|error| Issue {
            code: "invalid_json",
            path: String::new(),
            message: format!("{error}."),
            hint: if error.is_data() {
                "Check the field names and value types against spec.schema.json."
            } else {
                "Correct the JSON syntax at the reported line and column."
            }
            .into(),
        })
    }
}

/// Check connections in a domain without a component catalog.
pub fn validate(spec: &DiagramSpec) -> Vec<Issue> {
    validate_with_catalog(spec, None)
}

/// When a catalog is supplied, qualified endpoints must name a declared port.
pub fn validate_with_catalog(spec: &DiagramSpec, catalog: Option<&[Component]>) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut nodes = BTreeMap::new();

    for (index, node) in spec.nodes.iter().enumerate() {
        let first = *nodes.entry(node.id.as_str()).or_insert(index);
        if first != index {
            issues.push(Issue {
                code: "duplicate_id",
                path: format!("/nodes/{index}/id"),
                message: format!(
                    "Node ID '{}' is already used at /nodes/{first}/id.",
                    node.id
                ),
                hint: "Give this node a unique ID and update its edge references.".into(),
            });
        }
    }

    for (index, edge) in spec.edges.iter().enumerate() {
        for (field, endpoint) in [("from", &edge.from), ("to", &edge.to)] {
            let mut parts = endpoint.splitn(2, '.');
            let id = parts.next().unwrap_or_default();
            let Some(&node_index) = nodes.get(id) else {
                issues.push(Issue {
                    code: "unknown_node",
                    path: format!("/edges/{index}/{field}"),
                    message: format!("Endpoint '{endpoint}' refers to unknown node '{id}'."),
                    hint: node_hint(&nodes),
                });
                continue;
            };
            let node = &spec.nodes[node_index];
            if let Some(port) = parts.next()
                && let Some(hint) = port_hint(node, port, catalog)
            {
                issues.push(Issue {
                    code: "unknown_port",
                    path: format!("/edges/{index}/{field}"),
                    message: format!(
                        "No port '{port}' is defined for '{}' node '{id}'.",
                        node.kind
                    ),
                    hint,
                });
            }
        }
    }
    issues
}

fn node_hint(nodes: &BTreeMap<&str, usize>) -> String {
    if nodes.is_empty() {
        return "Add a node to /nodes and use its ID in this endpoint.".into();
    }
    let ids = nodes.keys().copied().collect::<Vec<_>>().join(", ");
    format!("Use an existing node ID ({ids}) or add the missing node to /nodes.")
}

fn port_hint(node: &crate::Node, port: &str, catalog: Option<&[Component]>) -> Option<String> {
    let id = &node.id;
    let Some(catalog) = catalog else {
        return port
            .is_empty()
            .then(|| format!("Remove the trailing dot to refer to node '{id}'."));
    };
    // An unknown type is reported by the domain once, at its `type` field.
    // Its ports are unknowable until the type is fixed, so stay quiet here.
    let ports = catalog
        .iter()
        .find(|component| component.kind == node.kind)?
        .ports
        .as_slice();
    if ports.iter().any(|name| name == port) {
        return None;
    }
    let hint = if ports.is_empty() {
        format!("Use '{id}' to connect to the node without naming a port.")
    } else {
        let endpoints = ports
            .iter()
            .map(|name| format!("{id}.{name}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("Use one of these endpoints: {endpoints}.")
    };
    Some(hint)
}
