//! Coordinate planes: labelled points joined by straight segments.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use plzdiagram_core::{Component, DiagramSpec, Issue, Node};

use crate::input::{closest_kind, issue, valid_id};
use crate::{Builtin, Engine};

pub mod layout;
pub mod svg;

pub const DOMAIN: Builtin = ENGINE.builtin();

static ENGINE: Engine = Engine {
    id: "math",
    catalog: &CATALOG,
    checks: validate,
    layout: layout::layout,
};

pub const KINDS: [&str; 1] = ["point"];
/// Required numeric properties of a point.
pub const COORDINATES: [&str; 2] = ["x", "y"];
/// Larger values leave too little precision for readable ticks.
pub const MAX_COORDINATE: f64 = 1e9;

/// Segments join whole points, so there are no ports.
pub static CATALOG: LazyLock<Vec<Component>> = LazyLock::new(|| {
    KINDS
        .iter()
        .map(|kind| Component {
            kind: (*kind).into(),
            ports: Vec::new(),
        })
        .collect()
});

fn coordinate(node: &Node, key: &str) -> Option<f64> {
    node.props
        .get(key)?
        .as_f64()
        .filter(|value| value.abs() <= MAX_COORDINATE)
}

fn coordinates(node: &Node) -> Option<[f64; 2]> {
    Some([coordinate(node, "x")?, coordinate(node, "y")?])
}

fn validate(spec: &DiagramSpec, issues: &mut Vec<Issue>) {
    let mut points = BTreeMap::new();
    for (index, node) in spec.nodes.iter().enumerate() {
        // A repeated ID has no single position, so its segments are checked after the repair.
        points
            .entry(node.id.as_str())
            .and_modify(|position| *position = None)
            .or_insert(coordinates(node));
        if !valid_id(&node.id) {
            issues.push(issue(
                "invalid_id",
                format!("/nodes/{index}/id"),
                format!("Invalid math ID '{}'.", node.id),
                "Use one or more ASCII letters, digits, underscores or hyphens. Put other text in label.",
            ));
        }
        if KINDS.contains(&node.kind.as_str()) {
            check_props(index, node, issues);
        } else {
            let hint = match closest_kind(&node.kind, KINDS) {
                Some(kind) => format!("Did you mean '{kind}'?"),
                None => {
                    "Use 'point' with numeric x and y props. Draw lines as edges between points."
                        .into()
                }
            };
            issues.push(issue(
                "unknown_component",
                format!("/nodes/{index}/type"),
                format!("Unknown math node type '{}'.", node.kind),
                hint,
            ));
        }
    }
    for (index, edge) in spec.edges.iter().enumerate() {
        let (Some(from), Some(to)) = (points.get(edge.from.as_str()), points.get(edge.to.as_str()))
        else {
            continue;
        };
        if edge.from == edge.to || from.is_some() && from == to {
            issues.push(issue(
                "degenerate_segment",
                format!("/edges/{index}/to"),
                format!(
                    "The segment from '{}' to '{}' has zero length.",
                    edge.from, edge.to
                ),
                "Connect two points with different coordinates, or remove this edge.",
            ));
        }
    }
}

fn check_props(index: usize, node: &Node, issues: &mut Vec<Issue>) {
    let base = format!("/nodes/{index}/props");
    for key in node.props.keys() {
        if !COORDINATES.contains(&key.as_str()) {
            let escaped = key.replace('~', "~0").replace('/', "~1");
            issues.push(issue(
                "unknown_property",
                format!("{base}/{escaped}"),
                format!("'{}' does not accept '{key}'.", node.kind),
                "Use x and y for the position, or remove it.",
            ));
        }
    }
    for key in COORDINATES {
        let (code, message) = match node.props.get(key) {
            None => (
                "missing_property",
                format!("Missing required property '{key}'."),
            ),
            Some(_) if coordinate(node, key).is_none() => {
                ("invalid_property", format!("Invalid value for '{key}'."))
            }
            Some(_) => continue,
        };
        issues.push(issue(
            code,
            format!("{base}/{key}"),
            message,
            format!(
                "Supply the {key} coordinate as an unquoted number from -1000000000 to 1000000000, such as 2.5."
            ),
        ));
    }
}
