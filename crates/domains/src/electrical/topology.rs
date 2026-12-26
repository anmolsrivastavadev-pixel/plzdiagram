//! Run only after IDs, properties and port names have passed validation.
use std::collections::{BTreeMap, BTreeSet};

use plzdiagram_core::{DiagramSpec, Issue, Node};

use super::{CATALOG, issue};

type Net = usize;
type Pin<'a> = (&'a str, usize);

struct Circuit<'a> {
    pins: BTreeMap<Pin<'a>, Net>,
    terminals: Vec<usize>,
    branches: BTreeMap<&'a str, [Net; 2]>,
}

impl<'a> Circuit<'a> {
    fn build(spec: &'a DiagramSpec) -> Self {
        // As in layout, each wire to a pinless custom box uses a separate end.
        let mut boxes: BTreeMap<_, usize> = spec
            .nodes
            .iter()
            .filter(|n| n.kind == "custom")
            .map(|n| (n.id.as_str(), 0))
            .collect();
        let mut pin = |name: &'a str| {
            let Some(end) = boxes.get_mut(name) else {
                return (name, 0);
            };
            *end += 1;
            (name, *end)
        };
        let mut wires = BTreeMap::<Pin, Vec<Pin>>::new();
        for edge in &spec.edges {
            let (a, b) = (pin(&edge.from), pin(&edge.to));
            wires.entry(a).or_default().push(b);
            wires.entry(b).or_default().push(a);
        }
        let mut pins = BTreeMap::new();
        let mut terminals = Vec::new();
        let taps: BTreeSet<_> = spec
            .nodes
            .iter()
            .filter(|n| matches!(n.kind.as_str(), "voltmeter" | "ground"))
            .map(|n| n.id.as_str())
            .collect();
        while let Some((&start, _)) = wires.first_key_value() {
            let mut stack = vec![start];
            let mut count = 0;
            while let Some(pin) = stack.pop() {
                if let Some(neighbors) = wires.remove(&pin) {
                    pins.insert(pin, terminals.len());
                    stack.extend(neighbors);
                    if !taps.contains(pin.0.split('.').next().unwrap()) {
                        count += 1;
                    }
                }
            }
            terminals.push(count);
        }
        let mut circuit = Self {
            pins,
            terminals,
            branches: BTreeMap::new(),
        };
        for (id, count) in boxes {
            if count == 2 {
                circuit
                    .branches
                    .insert(id, [circuit.pins[&(id, 1)], circuit.pins[&(id, 2)]]);
            }
        }
        for node in &spec.nodes {
            if node.kind != "voltmeter"
                && let Some(pair) = circuit.pair(node)
            {
                circuit.branches.insert(&node.id, pair);
            }
        }
        circuit
    }

    fn pair(&self, node: &Node) -> Option<[Net; 2]> {
        let component = CATALOG.iter().find(|c| c.kind == node.kind)?;
        let [a, b] = component.ports.as_slice() else {
            return None;
        };
        let net = |port: &str| {
            self.pins
                .get(&(format!("{}.{port}", node.id).as_str(), 0))
                .copied()
        };
        Some([net(a)?, net(b)?])
    }

    fn measure(&self, index: usize, node: &Node) -> Result<(), Issue> {
        let path = format!("/nodes/{index}");
        let Some([start, end]) = self.pair(node) else {
            return Err(issue(
                "unconnected_meter",
                path,
                format!("Meter '{}' has a lead with no wire.", node.id),
                format!(
                    "Wire both '{}.positive' and '{}.negative'.",
                    node.id, node.id
                ),
            ));
        };
        if start == end {
            return Err(issue(
                "shorted_meter",
                path,
                format!("Both leads of meter '{}' are on the same net.", node.id),
                "Connect the leads to distinct nets.",
            ));
        }
        if node.kind == "ammeter" {
            // Count the meter itself. One side may feed several branches.
            let [a, b] = [self.terminals[start], self.terminals[end]];
            let shunt = self.branches.iter().any(|(id, pair)| {
                *id != node.id && (*pair == [start, end] || *pair == [end, start])
            });
            if a.min(b) != 2 || shunt {
                return Err(issue(
                    "not_in_series",
                    path,
                    format!("Ammeter '{}' is not in series in a single branch.", node.id),
                    "Insert the meter into a wire with one unbranched end. Avoid bridging another part.",
                ));
            }
            return Ok(());
        }
        let path = format!("{path}/props/across");
        let mut current = start;
        let mut seen = BTreeSet::from([start]);
        for (i, target) in node.props["across"].as_array().unwrap().iter().enumerate() {
            let id = target.as_str().unwrap();
            let Some(&[x, y]) = self.branches.get(id) else {
                return Err(issue(
                    "invalid_measurement_target",
                    format!("{path}/{i}"),
                    format!(
                        "Voltmeter '{}' lists '{id}', which is not a connected two-pin branch.",
                        node.id
                    ),
                    "Name an existing two-pin component with both pins wired. Omit voltage probes.",
                ));
            };
            let next = if current == x { y } else { x };
            if (current != x && current != y) || !seen.insert(next) {
                return Err(issue(
                    "not_parallel",
                    format!("{path}/{i}"),
                    format!(
                        "The path of voltmeter '{}' breaks or loops at '{id}'.",
                        node.id
                    ),
                    "List consecutive components from the positive probe without revisiting a net.",
                ));
            }
            current = next;
        }
        if current != end {
            return Err(issue(
                "not_parallel",
                path,
                format!(
                    "The negative probe of voltmeter '{}' is off the measured path.",
                    node.id
                ),
                format!(
                    "Move '{}.negative' to the far end of the path or correct 'across'.",
                    node.id
                ),
            ));
        }
        Ok(())
    }
}

pub(super) fn check(spec: &DiagramSpec, issues: &mut Vec<Issue>) {
    let circuit = std::cell::LazyCell::new(|| Circuit::build(spec));
    for (i, node) in spec.nodes.iter().enumerate() {
        if matches!(node.kind.as_str(), "ammeter" | "voltmeter")
            && let Err(error) = circuit.measure(i, node)
        {
            issues.push(error);
        }
    }
}
