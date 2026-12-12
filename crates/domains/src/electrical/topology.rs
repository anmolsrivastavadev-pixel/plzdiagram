use std::collections::{BTreeMap, BTreeSet};

use plzdiagram_core::{DiagramSpec, Issue, Node};

use super::{issue, lookup};

type Net = usize;

/// A net is a connected set of pins joined by wires alone. Component sections
/// can be traversed by a measurement but never merge their two nets.
struct Circuit<'a> {
    pins: BTreeMap<&'a str, Net>,
    connections: Vec<usize>,
    branches: BTreeMap<[Net; 2], usize>,
}

impl<'a> Circuit<'a> {
    fn build(spec: &'a DiagramSpec, nodes: &BTreeMap<&str, &Node>) -> Self {
        let mut wires = BTreeMap::<&str, Vec<&str>>::new();
        for edge in &spec.edges {
            wires.entry(&edge.from).or_default().push(&edge.to);
            wires.entry(&edge.to).or_default().push(&edge.from);
        }

        let mut pins = BTreeMap::new();
        let mut connections = Vec::new();
        while let Some((&start, _)) = wires.first_key_value() {
            let mut stack = vec![start];
            let mut count = 0;
            while let Some(pin) = stack.pop() {
                let Some(neighbors) = wires.remove(pin) else {
                    continue;
                };
                pins.insert(pin, connections.len());
                stack.extend(neighbors);
                let (id, port) = pin.split_once('.').unwrap();
                let node = nodes[id];
                let part = lookup(&node.kind).unwrap();
                if !matches!(node.kind.as_str(), "junction" | "test_point")
                    && !part.sense.is_some_and(|pair| pair.contains(&port))
                {
                    count += 1;
                }
            }
            connections.push(count);
        }
        let mut circuit = Self {
            pins,
            connections,
            branches: BTreeMap::new(),
        };
        for node in &spec.nodes {
            for section in lookup(&node.kind).unwrap().sections {
                for (i, pin) in section.iter().enumerate() {
                    for other in &section[..i] {
                        if let [Some(x), Some(y)] = circuit.pair(node, [pin, other]) {
                            *circuit.branches.entry(sorted(x, y)).or_default() += 1;
                        }
                    }
                }
            }
        }
        circuit
    }

    fn net(&self, node: &Node, port: &str) -> Option<Net> {
        self.pins
            .get(format!("{}.{port}", node.id).as_str())
            .copied()
    }

    fn pair(&self, node: &Node, ports: [&str; 2]) -> [Option<Net>; 2] {
        ports.map(|p| self.net(node, p))
    }

    fn leads(&self, node: &Node, ports: [&str; 2], path: &str) -> Result<[Net; 2], Issue> {
        let [a, b] = ports;
        let [Some(x), Some(y)] = self.pair(node, ports) else {
            return Err(issue(
                "unconnected_meter",
                path.into(),
                format!(
                    "Wire both '{}.{a}' and '{}.{b}' to the circuit.",
                    node.id, node.id
                ),
            ));
        };
        if x == y {
            return Err(issue(
                "shorted_meter",
                path.into(),
                format!("'{a}' and '{b}' share a net. Connect the leads to distinct nets."),
            ));
        }
        Ok([x, y])
    }

    fn parallel(
        &self,
        node: &Node,
        ports: [&str; 2],
        path: &str,
        nodes: &BTreeMap<&str, &Node>,
    ) -> Result<(), Issue> {
        let [start, end] = self.leads(node, ports, path)?;
        let path = format!("{path}/props/across");
        let mut reachable = BTreeSet::from([start]);
        let targets = node.props["across"].as_array().unwrap();
        for (i, item) in targets.iter().enumerate() {
            let id = item.as_str().unwrap();
            let Some(target) = nodes.get(id).filter(|_| id != node.id) else {
                return Err(issue(
                    "invalid_measurement_target",
                    format!("{path}/{i}"),
                    format!(
                        "'{id}' must refer to another component. Use an existing component ID along the measured path."
                    ),
                ));
            };

            // Advance through exactly one section of the named component.
            // Never jump between the two windings of a transformer, for example.
            let mut next = BTreeSet::new();
            for section in lookup(&target.kind).unwrap().sections {
                let nets: Vec<_> = section
                    .iter()
                    .filter_map(|pin| self.net(target, pin))
                    .collect();
                for &out in &nets {
                    if nets
                        .iter()
                        .any(|input| *input != out && reachable.contains(input))
                    {
                        next.insert(out);
                    }
                }
            }
            // A path cannot loop back through either probe.
            next.remove(&start);
            if i + 1 < targets.len() {
                next.remove(&end);
            }
            if next.is_empty() {
                return Err(issue(
                    "not_parallel",
                    format!("{path}/{i}"),
                    format!(
                        "Cannot trace through '{id}'. Wire both ends of the section and list components in order from '{}.{}'.",
                        node.id, ports[0]
                    ),
                ));
            }
            reachable = next;
        }
        if !reachable.contains(&end) {
            return Err(issue(
                "not_parallel",
                path,
                format!(
                    "Connect '{}.{}' to the far end of the measured path or correct 'across'.",
                    node.id, ports[1]
                ),
            ));
        }
        Ok(())
    }

    fn series(&self, node: &Node, ports: [&str; 2], path: &str) -> Result<(), Issue> {
        let [x, y] = self.leads(node, ports, path)?;
        let [left, right] = [self.connections[x], self.connections[y]];
        // Each count includes the meter itself. One side must have exactly
        // one other terminal. The other side can feed parallel branches.
        if left < 2
            || right < 2
            || (left > 2 && right > 2)
            || self.branches.get(&sorted(x, y)) != Some(&1)
        {
            return Err(issue(
                "not_in_series",
                path.into(),
                format!(
                    "Insert '{}.{}' and '{}.{}' into a wire in series. Leave at least one side unbranched and do not bridge another component.",
                    node.id, ports[0], node.id, ports[1]
                ),
            ));
        }
        Ok(())
    }
}

fn sorted(x: Net, y: Net) -> [Net; 2] {
    [x.min(y), x.max(y)]
}

pub(super) fn check(spec: &DiagramSpec, nodes: &BTreeMap<&str, &Node>, issues: &mut Vec<Issue>) {
    let circuit = std::cell::OnceCell::new();
    for (i, node) in spec.nodes.iter().enumerate() {
        let part = lookup(&node.kind).unwrap();
        if part.sense.is_none() && part.series.is_none() {
            continue;
        }
        let circuit = circuit.get_or_init(|| Circuit::build(spec, nodes));
        let path = format!("/nodes/{i}");
        if let Some(ports) = part.sense
            && let Err(error) = circuit.parallel(node, ports, &path, nodes)
        {
            issues.push(error);
        }
        if let Some(ports) = part.series
            && let Err(error) = circuit.series(node, ports, &path)
        {
            issues.push(error);
        }
    }
}
