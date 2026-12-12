//! Series-loop layout: the battery stands upright on the left edge and the
//! other parts sit clockwise around a rectangle on a fixed grid, joined by
//! right-angle wires. Branches and separate loops are not supported yet.

use std::collections::{BTreeMap, BTreeSet};

use plzdiagram_core::{DiagramSpec, Geometry, Issue, Placement, ResolvedLayout, Scene, Version};

use super::CATALOG;

const GRID: f64 = 20.0;
/// A part is 40 x 20 (20 x 40 when upright): half its long and short sides.
const HALF_LONG: f64 = GRID;
const HALF_SHORT: f64 = GRID / 2.0;
/// Room for one part and the wire after it along a side of the loop.
const SLOT: f64 = 4.0 * GRID;
const SOURCE: &str = "battery";
const HINT: &str = "Only series loops are supported for now: one battery and two-pin parts \
                    joined in a single ring, with every pin on exactly one wire.";
/// Direction of travel on each side, clockwise: left (going up), top, right, bottom.
const TRAVEL: [Point; 4] = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];

type Point = [f64; 2];
/// A pin as (node index, port index in the catalog).
type Pin = (usize, usize);

struct Circuit {
    ports: Vec<&'static [String]>,
    /// The two pins of each spec edge, `from` first.
    wires: Vec<[Pin; 2]>,
    battery: usize,
}

/// One part reached while walking the loop: the pin we arrive at and the wire used.
struct Step {
    node: usize,
    entry: usize,
    wire: usize,
}

/// Lay out a circuit that is a single series loop around one battery.
pub fn layout(spec: &DiagramSpec) -> Result<ResolvedLayout, Vec<Issue>> {
    let issues = crate::validate(spec);
    if !issues.is_empty() {
        return Err(issues);
    }
    let circuit = connect(spec)?;
    let steps = walk(spec, &circuit)?;
    Ok(place(spec, &circuit, &steps))
}

fn unsupported(path: String, message: String, fix: &str) -> Issue {
    let hint = format!("{fix} {HINT}");
    let code = "unsupported_topology";
    Issue {
        code,
        path,
        message,
        hint,
    }
}

/// Resolve every wire to two catalog pins and check each pin has exactly one wire.
fn connect(spec: &DiagramSpec) -> Result<Circuit, Vec<Issue>> {
    let mut issues = Vec::new();
    let (mut ports, mut batteries) = (Vec::new(), Vec::new());
    for (i, node) in spec.nodes.iter().enumerate() {
        let (kind, path) = (&node.kind, format!("/nodes/{i}/type"));
        let part = CATALOG.iter().find(|part| &part.kind == kind);
        match part.map(|part| part.ports.len()) {
            None => {
                let kinds: Vec<_> = CATALOG.iter().map(|part| part.kind.as_str()).collect();
                let message = format!("Part type '{kind}' is not in the electrical catalog.");
                let hint = format!("Use one of these types: {}.", kinds.join(", "));
                issues.push(Issue {
                    code: "unknown_component",
                    path,
                    message,
                    hint,
                });
            }
            Some(2) if kind != SOURCE || batteries.is_empty() => {}
            Some(2) => {
                let message = format!(
                    "'{}' is a second battery; /nodes/{} is the source.",
                    node.id, batteries[0]
                );
                issues.push(unsupported(path, message, "Remove the extra battery."));
            }
            Some(n) => {
                let message =
                    format!("'{kind}' has {n} pins; the layout places two-pin parts only.");
                issues.push(unsupported(path, message, "Use a two-pin part here."));
            }
        }
        if kind == SOURCE {
            batteries.push(i);
        }
        ports.push(part.map(|part| part.ports.as_slice()).unwrap_or_default());
    }
    if batteries.is_empty() {
        let message = "The circuit has no battery to start the loop from.".into();
        issues.push(unsupported(
            "/nodes".into(),
            message,
            "Add a 'battery' node to the loop.",
        ));
    }

    let mut first_use = BTreeMap::new();
    let mut wires = Vec::new();
    for (e, edge) in spec.edges.iter().enumerate() {
        let mut wire = [(0, 0); 2];
        for (end, field, endpoint) in [(0, "from", &edge.from), (1, "to", &edge.to)] {
            let path = format!("/edges/{e}/{field}");
            // Validation has already checked the node and any named port.
            let (id, port) = endpoint.split_once('.').unwrap_or((endpoint, ""));
            let node = spec.nodes.iter().position(|n| n.id == id).unwrap();
            let Some(p) = ports[node].iter().position(|name| name == port) else {
                if !ports[node].is_empty() {
                    let message = format!("Endpoint '{endpoint}' does not name a pin of '{id}'.");
                    let pins: Vec<_> = ports[node].iter().map(|p| format!("{id}.{p}")).collect();
                    let hint = format!("Use one of these endpoints: {}.", pins.join(", "));
                    issues.push(Issue {
                        code: "missing_port",
                        path,
                        message,
                        hint,
                    });
                }
                continue;
            };
            wire[end] = (node, p);
            if let Some(first) = first_use.get(&(node, p)) {
                let message = format!("Pin '{id}.{port}' is already wired at {first}: a branch.");
                issues.push(unsupported(
                    path,
                    message,
                    "Give every pin exactly one wire.",
                ));
            } else {
                first_use.insert((node, p), path);
            }
        }
        wires.push(wire);
    }
    for (i, node) in spec.nodes.iter().enumerate() {
        for (p, port) in ports[i].iter().enumerate() {
            if !first_use.contains_key(&(i, p)) {
                let id = &node.id;
                let message = format!("Pin '{id}.{port}' has no wire, so '{id}' is dangling.");
                let fix = format!("Wire '{id}.{port}' to the next part to close the loop.");
                issues.push(unsupported(format!("/nodes/{i}"), message, &fix));
            }
        }
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    let battery = batteries[0];
    Ok(Circuit {
        ports,
        wires,
        battery,
    })
}

/// Follow the wires from the battery's first pin, through each part, back to the battery.
fn walk(spec: &DiagramSpec, circuit: &Circuit) -> Result<Vec<Step>, Vec<Issue>> {
    let mut across = BTreeMap::new();
    for (w, &[a, b]) in circuit.wires.iter().enumerate() {
        across.insert(a, (w, b));
        across.insert(b, (w, a));
    }
    let mut steps = Vec::new();
    let mut pin = (circuit.battery, 0);
    loop {
        // Every pin has one wire and every part two pins, so this ends at the battery.
        let (wire, (node, entry)) = across[&pin];
        steps.push(Step { node, entry, wire });
        if node == circuit.battery {
            break;
        }
        pin = (node, 1 - entry);
    }
    let mut issues = Vec::new();
    if let [only] = &steps[..] {
        let message = "This wire shorts the battery: no part is in the loop.".into();
        let fix = "Put at least one part between the battery's pins.";
        issues.push(unsupported(format!("/edges/{}", only.wire), message, fix));
    }
    let on_loop: BTreeSet<_> = steps.iter().map(|step| step.node).collect();
    for (i, node) in spec.nodes.iter().enumerate() {
        if !on_loop.contains(&i) {
            let message = format!("'{}' is on a separate loop, not the battery's.", node.id);
            let fix = "Join every part into the battery's loop.";
            issues.push(unsupported(format!("/nodes/{i}"), message, fix));
        }
    }
    if issues.is_empty() {
        Ok(steps)
    } else {
        Err(issues)
    }
}

fn snap(value: f64) -> f64 {
    (value / GRID).round() * GRID
}

/// Position of the k-th of `count` parts spread evenly along a side of `length`.
fn spread(k: usize, count: usize, length: f64) -> f64 {
    snap(length * (k + 1) as f64 / (count + 1) as f64)
}

/// Spread the parts over the top, right and bottom sides and wire them in loop order.
fn place(spec: &DiagramSpec, circuit: &Circuit, steps: &[Step]) -> ResolvedLayout {
    let parts = steps.len() - 1;
    let right = if parts >= 2 { (parts / 3).max(1) } else { 0 };
    let top = (parts - right).div_ceil(2);
    let bottom = parts - right - top;
    let width = SLOT * (top.max(bottom) + 1) as f64;
    let height = SLOT * (right.max(1) + 1) as f64;
    let corners = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];

    let mut nodes = BTreeMap::new();
    // Each pin's position and the loop side it lies on.
    let mut pins = BTreeMap::new();
    let mut put = |node: usize, entry: usize, side: usize, center: Point| {
        let d = TRAVEL[side];
        let along = |t: f64| [center[0] + d[0] * t, center[1] + d[1] * t];
        let [half_x, half_y] = [d[0], d[1]].map(|t| if t == 0.0 { HALF_SHORT } else { HALF_LONG });
        let names = circuit.ports[node];
        let [arrive, leave] = [along(-HALF_LONG), along(HALF_LONG)];
        pins.insert((node, entry), (arrive, side));
        pins.insert((node, 1 - entry), (leave, side));
        let placement = Placement {
            min: [center[0] - half_x, center[1] - half_y],
            max: [center[0] + half_x, center[1] + half_y],
            ports: BTreeMap::from([
                (names[entry].clone(), arrive),
                (names[1 - entry].clone(), leave),
            ]),
        };
        nodes.insert(spec.nodes[node].id.clone(), placement);
    };
    put(circuit.battery, 1, 0, [0.0, snap(height / 2.0)]);
    for (i, step) in steps[..parts].iter().enumerate() {
        let (side, center) = if i < top {
            (1, [spread(i, top, width), 0.0])
        } else if i < top + right {
            (2, [width, spread(i - top, right, height)])
        } else {
            (3, [width - spread(i - top - right, bottom, width), height])
        };
        put(step.node, step.entry, side, center);
    }
    // The walk ends on the battery's lower pin, after the bottom-left corner.
    pins.entry((circuit.battery, 1))
        .and_modify(|(_, side)| *side = 4);

    let mut routes = vec![Vec::new(); circuit.wires.len()];
    let mut from = (circuit.battery, 0);
    for step in steps {
        let to = (step.node, step.entry);
        let ((start, start_side), (end, end_side)) = (pins[&from], pins[&to]);
        let mut route = vec![start];
        route.extend_from_slice(&corners[start_side..end_side]);
        route.push(end);
        if circuit.wires[step.wire][0] != from {
            route.reverse();
        }
        routes[step.wire] = route;
        from = (step.node, 1 - step.entry);
    }
    ResolvedLayout {
        version: Version::Draft1,
        spec: spec.clone(),
        geometry: Geometry::Plane(Scene { nodes, routes }),
    }
}
