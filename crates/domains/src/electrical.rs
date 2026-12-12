//! Electrical input checks. Layout is still independent of validation.
pub mod catalog;
mod topology;

use std::collections::{BTreeMap, BTreeSet};

use plzdiagram_core::{DiagramSpec, Issue, Node};
use serde_json::Value;

use crate::Builtin;
use catalog::{Argument, CATALOG, Part, lookup};

pub const DOMAIN: Builtin = Builtin {
    id: "electrical",
    engine: None,
};

pub const ID_PATTERN: &str = "^[A-Za-z0-9_-]+$";
pub const ENDPOINT_PATTERN: &str = r"^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$";

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn issue(code: &'static str, path: String, message: impl Into<String>) -> Issue {
    Issue {
        code,
        path,
        message: message.into(),
    }
}

pub(super) fn validate(spec: &DiagramSpec, issues: &mut Vec<Issue>) {
    let mut nodes = BTreeMap::new();
    for (index, node) in spec.nodes.iter().enumerate() {
        nodes.insert(node.id.as_str(), node);
        if !valid_id(&node.id) {
            issues.push(issue("invalid_id", format!("/nodes/{index}/id"),
                "Use a nonempty electrical ID containing only letters A-Z, a-z, digits, '_' or '-'."));
        }
        if let Some(part) = lookup(&node.kind) {
            check_props(index, node, part, issues);
        } else {
            let kinds = CATALOG
                .iter()
                .flat_map(|p| p.kinds)
                .copied()
                .collect::<Vec<_>>();
            issues.push(issue(
                "unknown_component",
                format!("/nodes/{index}/type"),
                format!(
                    "Unknown component '{}'. Choose one of {}.",
                    node.kind,
                    kinds.join(", ")
                ),
            ));
        }
    }

    let mut wires = BTreeSet::new();
    for (index, edge) in spec.edges.iter().enumerate() {
        for (key, endpoint) in [("from", &edge.from), ("to", &edge.to)] {
            let path = format!("/edges/{index}/{key}");
            let Some((id, port)) = endpoint
                .split_once('.')
                .filter(|(id, pin)| valid_id(id) && valid_id(pin))
            else {
                issues.push(issue(
                    "invalid_endpoint",
                    path,
                    "Use a component ID and one pin, e.g. 'R1.a'.",
                ));
                continue;
            };
            // Common validation already reports missing node IDs.
            let Some(node) = nodes.get(id) else { continue };
            let Some(part) = lookup(&node.kind) else {
                continue;
            };
            let ports = if node.kind == "ic" {
                let Some(pins) = node.props.get("pins").and_then(Value::as_array) else {
                    continue;
                };
                pins.iter().filter_map(Value::as_str).collect::<Vec<_>>()
            } else {
                part.ports().collect()
            };
            if !ports.contains(&port) {
                issues.push(issue(
                    "unknown_port",
                    path,
                    format!(
                        "'{}' has no pin '{port}'. Use one of {} on '{id}'.",
                        node.kind,
                        ports.join(", ")
                    ),
                ));
            }
        }
        let mut pair = [&edge.from, &edge.to];
        pair.sort();
        if edge.from == edge.to {
            issues.push(issue(
                "self_wire",
                format!("/edges/{index}/to"),
                "Connect two different pins or remove this wire.",
            ));
        } else if !wires.insert(pair) {
            issues.push(issue(
                "duplicate_wire",
                format!("/edges/{index}"),
                "Remove this repeated wire. Wire direction does not matter.",
            ));
        }
    }

    // Don't infer measurements from a partial or ambiguous graph.
    if issues.is_empty() {
        topology::check(spec, &nodes, issues);
    }
}

fn check_props(index: usize, node: &Node, part: &Part, issues: &mut Vec<Issue>) {
    let base = format!("/nodes/{index}/props");
    for key in node.props.keys() {
        if !part.props.iter().any(|(name, _)| *name == key) {
            let escaped = key.replace('~', "~0").replace('/', "~1");
            let allowed = part.props.iter().map(|(name, _)| *name).collect::<Vec<_>>();
            let hint = if allowed.is_empty() {
                "Remove it.".into()
            } else {
                format!("Use {} or remove it.", allowed.join(", "))
            };
            issues.push(issue(
                "unknown_property",
                format!("{base}/{escaped}"),
                format!("'{}' does not accept '{key}'. {hint}", node.kind),
            ));
        }
    }
    for &(name, arg) in part.props {
        let path = format!("{base}/{name}");
        let Some(value) = node.props.get(name) else {
            if arg.required() {
                issues.push(issue(
                    "missing_property",
                    path,
                    format!("Add '{name}' to props. {}", arg.hint()),
                ));
            }
            continue;
        };
        if matches!(arg, Argument::Across | Argument::Pins)
            && let Some(items) = value.as_array().filter(|items| !items.is_empty())
        {
            let mut seen = BTreeSet::new();
            for (i, item) in items.iter().enumerate() {
                if !item.as_str().is_some_and(|s| valid_id(s) && seen.insert(s)) {
                    issues.push(issue("invalid_property", format!("{path}/{i}"), arg.hint()));
                }
            }
        } else if !arg.accepts(value) {
            issues.push(issue("invalid_property", path, arg.hint()));
        }
    }
}

impl Argument {
    fn accepts(self, value: &Value) -> bool {
        match self {
            Self::Number => value.is_number(),
            Self::Positive => value.as_f64().is_some_and(|n| n > 0.0),
            Self::NonNegative => value.as_f64().is_some_and(|n| n >= 0.0),
            Self::Count => value.as_f64().is_some_and(|n| n >= 1.0 && n.fract() == 0.0),
            Self::Fraction => value.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n)),
            Self::Choice(choices) => value.as_str().is_some_and(|s| choices.contains(&s)),
            Self::Across | Self::Pins => false, // Lists get per-item checks above.
        }
    }

    fn hint(self) -> String {
        match self {
            Self::Number => "Supply a number in the indicated unit.",
            Self::Positive => "Supply a number greater than zero.",
            Self::NonNegative => "Supply a number greater than or equal to zero.",
            Self::Count => "Supply a positive integer.",
            Self::Fraction => "Supply a fraction between 0 and 1 inclusive.",
            Self::Choice(choices) => return format!("Choose one of {}.", choices.join(", ")),
            Self::Pins => "List one or more distinct pin names using letters, digits, '_' or '-'.",
            Self::Across => "List distinct component IDs along the measured path from the positive probe to the negative probe, e.g. [\"R1\"].",
        }.into()
    }
}
