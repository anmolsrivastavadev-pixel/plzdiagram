//! Series-parallel layout on a fixed grid, with right-angle wires and the battery
//! upright on the left. A plain series loop goes clockwise around a rectangle. With
//! parallel branches it becomes a ladder: rungs between an upper and a lower rail.

use std::collections::{BTreeMap, BTreeSet};

use plzdiagram_core::{DiagramSpec, Geometry, Issue, Placement, ResolvedLayout, Scene, Version};

use super::{CATALOG, LABEL_GAP, label_width};

const GRID: f64 = 20.0;
/// A part is 40 x 20 (20 x 40 when upright): half its long and short sides.
const HALF_LONG: f64 = GRID;
const HALF_SHORT: f64 = GRID / 2.0;
/// Room for one part and the wire after it along a side of the loop.
const SLOT: f64 = 4.0 * GRID;
const SOURCE: &str = "battery";
const HINT: &str = "Only series-parallel circuits are supported for now: one battery, two-pin \
                    parts in series or in parallel, and an optional ground at battery negative.";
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
    /// The net of each pin, at index `2 * node + port`.
    nets: Vec<usize>,
}

impl Circuit {
    fn net(&self, (node, port): Pin) -> usize {
        self.nets[2 * node + port]
    }
}

/// A two-terminal block of parts, oriented from its first net to its second.
#[derive(Clone)]
enum Tree {
    /// A part and its port on the block's first net.
    Part(usize, usize),
    Series(Vec<Tree>),
    Parallel(Vec<Tree>),
}

impl Tree {
    fn flip(self) -> Tree {
        match self {
            Tree::Part(node, entry) => Tree::Part(node, 1 - entry),
            Tree::Series(items) => Tree::Series(items.into_iter().rev().map(Tree::flip).collect()),
            Tree::Parallel(items) => Tree::Parallel(items.into_iter().map(Tree::flip).collect()),
        }
    }

    /// Join two blocks, flattening nested blocks of the same kind.
    fn join(self, other: Tree, parallel: bool) -> Tree {
        let mut items = Vec::new();
        for tree in [self, other] {
            match tree {
                Tree::Parallel(more) if parallel => items.extend(more),
                Tree::Series(more) if !parallel => items.extend(more),
                tree => items.push(tree),
            }
        }
        if parallel {
            Tree::Parallel(items)
        } else {
            Tree::Series(items)
        }
    }

    fn parts(&self, out: &mut Vec<Pin>) {
        match self {
            &Tree::Part(node, entry) => out.push((node, entry)),
            Tree::Series(items) | Tree::Parallel(items) => items.iter().for_each(|t| t.parts(out)),
        }
    }

    fn has_parallel(&self) -> bool {
        match self {
            Tree::Part(..) => false,
            Tree::Series(items) => items.iter().any(Tree::has_parallel),
            Tree::Parallel(_) => true,
        }
    }

    /// Height when drawn upright.
    fn height(&self) -> f64 {
        match self {
            Tree::Part(..) => SLOT,
            Tree::Series(items) => items.iter().map(Tree::height).sum(),
            Tree::Parallel(items) => items.iter().map(Tree::height).fold(0.0, f64::max),
        }
    }

    fn rung_width(&self, spec: &DiagramSpec) -> f64 {
        match self {
            &Tree::Part(i, _) => column_width(spec, i),
            Tree::Series(items) => items.iter().map(|t| t.rung_width(spec)).fold(0.0, f64::max),
            Tree::Parallel(items) => items.iter().map(|t| t.rung_width(spec)).sum(),
        }
    }
}

/// The layout and drawing must reserve space for exactly the same text.
pub(super) fn part_label(node: &plzdiagram_core::Node) -> String {
    let id = &node.id;
    let quantity = |key: &str, unit: &str| {
        let value = node.props.get(key)?.as_f64()?;
        let (scale, prefix) = match value.abs() {
            0.0 => (1., ""),
            n if n >= 1e6 => (1e6, "M"),
            n if n >= 1e3 => (1e3, "k"),
            n if n >= 1. => (1., ""),
            n if n >= 1e-3 => (1e-3, "m"),
            n if n >= 1e-6 => (1e-6, "µ"),
            n if n >= 1e-9 => (1e-9, "n"),
            n if n >= 1e-12 => (1e-12, "p"),
            _ => return Some(format!("{value:e} {unit}")),
        };
        let number = format!("{:.6}", value / scale);
        Some(format!(
            "{} {prefix}{unit}",
            number.trim_end_matches('0').trim_end_matches('.')
        ))
    };
    let value = node
        .label
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| match node.kind.as_str() {
            "resistor" => quantity("resistance_ohm", "Ω"),
            "battery" => quantity("voltage_v", "V"),
            "capacitor" => quantity("capacitance_f", "F"),
            "inductor" => quantity("inductance_h", "H"),
            "lamp" => quantity("power_w", "W").or_else(|| quantity("voltage_v", "V")),
            "diode" | "led" => quantity("forward_voltage_v", "V")
                .or_else(|| node.props.get("color")?.as_str().map(String::from)),
            "ammeter" => quantity("reading_a", "A")
                .or_else(|| quantity("range_a", "A").map(|v| format!("{v} range"))),
            "voltmeter" => quantity("reading_v", "V")
                .or_else(|| quantity("range_v", "V").map(|v| format!("{v} range"))),
            "switch" => node.props.get("state")?.as_str().map(String::from),
            _ => None,
        });
    match value {
        None => id.clone(),
        Some(text)
            if node.kind == SOURCE || text.split_whitespace().next() == Some(id.as_str()) =>
        {
            text
        }
        Some(text) => format!("{id} {text}"),
    }
}

fn column_width(spec: &DiagramSpec, index: usize) -> f64 {
    let node = &spec.nodes[index];
    let width = label_width(&part_label(node));
    let required = 2.0 * (HALF_SHORT + LABEL_GAP) + width;
    SLOT.max((required / GRID).ceil() * GRID)
}

struct Topology<'a> {
    circuit: Circuit,
    tree: Tree,
    ground: Option<(usize, bool, &'a plzdiagram_core::Node)>,
}

fn topology(spec: &DiagramSpec) -> Result<Topology<'_>, Vec<Issue>> {
    let issues = crate::validate(spec);
    if !issues.is_empty() {
        return Err(issues);
    }
    let mut circuit = connect(spec)?;
    // A ground reference is a tap, not a series element. Remove its wire
    // during reduction, retaining the original indices for diagnostics.
    let mut ground = None;
    for (i, node) in spec
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == "ground")
    {
        let pin = (i, 0);
        let wires: Vec<_> = circuit
            .wires
            .iter()
            .enumerate()
            .filter(|(_, w)| w.contains(&pin))
            .collect();
        let negative = (circuit.battery, 1);
        if ground.is_some() || wires.len() != 1 || !wires[0].1.contains(&negative) {
            let source = &spec.nodes[circuit.battery].id;
            return Err(vec![unsupported(
                format!("/nodes/{i}"),
                format!("Ground '{}' needs a single battery return tap.", node.id),
                &format!(
                    "Keep one ground and connect '{}.gnd' only to '{source}.negative'.",
                    node.id
                ),
            )]);
        }
        let index = wires[0].0;
        ground = Some((index, circuit.wires.remove(index)[0] == pin, node));
        // The reference cannot substitute for the return path. The series
        // walk below requires every remaining circuit pin to have a peer.
        if !circuit.wires.iter().any(|wire| wire.contains(&negative)) {
            let source = &spec.nodes[circuit.battery].id;
            return Err(vec![unsupported(
                format!("/nodes/{}", circuit.battery),
                format!("'{source}.negative' connects only to ground '{}'.", node.id),
                &format!("Add a return wire from the load to '{source}.negative'."),
            )]);
        }
    }
    let tree = reduce(spec, &circuit)?;
    Ok(Topology {
        circuit,
        tree,
        ground,
    })
}

/// Describe connections in electrical order, independent of node and wire order.
/// Imported scenes outside the supported topology still get a part inventory.
pub(super) fn description(spec: &DiagramSpec) -> String {
    fn part(n: &plzdiagram_core::Node) -> String {
        let kind = if n.kind == "led" { "LED" } else { &n.kind };
        let label = part_label(n);
        if n.kind == SOURCE && label != n.id {
            format!("battery {} ({label})", n.id)
        } else {
            format!("{kind} {label}")
        }
    }
    fn path(tree: &Tree, spec: &DiagramSpec) -> String {
        match tree {
            Tree::Part(i, _) => part(&spec.nodes[*i]),
            Tree::Series(items) => items
                .iter()
                .map(|item| path(item, spec))
                .collect::<Vec<_>>()
                .join(", then "),
            Tree::Parallel(items) => {
                let branches = items
                    .iter()
                    .map(|item| format!("({})", path(item, spec)))
                    .collect::<Vec<_>>()
                    .join(" and ");
                format!("{} parallel branches {branches}", items.len())
            }
        }
    }

    let Ok(Topology {
        circuit,
        tree,
        ground,
    }) = topology(spec)
    else {
        if spec.nodes.is_empty() {
            return "Empty electrical diagram.".into();
        }
        return format!(
            "Electrical diagram containing {}.",
            spec.nodes.iter().map(part).collect::<Vec<_>>().join(", ")
        );
    };
    let source = part(&spec.nodes[circuit.battery]);
    let mut text = format!(
        "From the positive terminal of {source} through {} to the negative terminal.",
        path(&tree, spec)
    );
    if let Some((_, _, reference)) = ground {
        text.push_str(&format!(
            " Ground {} connects to the negative terminal.",
            reference.id
        ));
    }
    text
}

/// Lay out a series-parallel circuit around one battery.
pub fn layout(spec: &DiagramSpec) -> Result<ResolvedLayout, Vec<Issue>> {
    let Topology {
        circuit,
        tree,
        ground,
    } = topology(spec)?;
    let mut result = place(spec, &circuit, &tree);
    if let Some((index, reversed, node)) = ground
        && let Geometry::Plane(scene) = &mut result.geometry
    {
        let source = &spec.nodes[circuit.battery].id;
        let start = scene.nodes[source].ports["negative"];
        let y = scene
            .routes
            .iter()
            .flatten()
            .map(|p| p[1])
            .fold(start[1], f64::max)
            + GRID;
        let end = [start[0], y];
        scene.nodes.insert(
            node.id.clone(),
            Placement {
                min: [start[0] - HALF_SHORT, y],
                max: [start[0] + HALF_SHORT, y + 2.0 * GRID],
                ports: BTreeMap::from([("gnd".into(), end)]),
            },
        );
        scene.routes.insert(
            index,
            if reversed {
                vec![end, start]
            } else {
                vec![start, end]
            },
        );
    }
    Ok(result)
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

/// Resolve every wire to two catalog pins, check each pin has a wire, and group pins into nets.
fn connect(spec: &DiagramSpec) -> Result<Circuit, Vec<Issue>> {
    let mut issues = Vec::new();
    let mut ports = Vec::new();
    let mut batteries: Vec<usize> = Vec::new();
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
            Some(1) if kind == "ground" => {}
            Some(2) if kind != SOURCE || batteries.is_empty() => {}
            Some(2) => {
                let message = format!(
                    "'{}' is a second battery; /nodes/{} is the source.",
                    node.id, batteries[0]
                );
                let fix = format!(
                    "Remove battery '{}' and reconnect its neighbours. Keep '{}' as the source.",
                    node.id, spec.nodes[batteries[0]].id
                );
                issues.push(unsupported(path, message, &fix));
            }
            Some(n) => {
                let message = format!(
                    "Part '{}' of type '{kind}' has {n} pins and cannot form a two-pin path.",
                    node.id
                );
                let fix = format!(
                    "Replace '{}' with a two-pin component such as a resistor and wire '{}.a' and '{}.b'.",
                    node.id, node.id, node.id
                );
                issues.push(unsupported(path, message, &fix));
            }
        }
        if kind == SOURCE {
            batteries.push(i);
        }
        ports.push(part.map(|part| part.ports.as_slice()).unwrap_or_default());
    }
    if batteries.is_empty() {
        let message = match spec.nodes.first() {
            Some(node) => format!("The circuit containing '{}' has no battery.", node.id),
            None => "The circuit is empty and needs a battery and a load.".into(),
        };
        issues.push(unsupported(
            "/nodes".into(),
            message,
            "Add a 'battery' with a unique ID. Connect its positive and negative pins to opposite ends of a load path.",
        ));
    }

    let mut wired = BTreeSet::new();
    let nodes: BTreeMap<_, _> = spec
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    let mut seen = BTreeMap::new();
    let mut wires = Vec::new();
    for (e, edge) in spec.edges.iter().enumerate() {
        let mut endpoints = [edge.from.as_str(), edge.to.as_str()];
        endpoints.sort_unstable();
        if endpoints[0] == endpoints[1] {
            issues.push(unsupported(
                format!("/edges/{e}/to"),
                format!("Wire starts and ends on '{}'.", edge.from),
                &format!(
                    "Remove /edges/{e} or change its target to a pin other than '{}'.",
                    edge.from
                ),
            ));
            continue;
        }
        if let Some(first) = seen.get(&endpoints) {
            issues.push(unsupported(
                format!("/edges/{e}"),
                format!(
                    "Wire from '{}' to '{}' repeats /edges/{first}.",
                    edge.from, edge.to
                ),
                &format!("Delete /edges/{e} and keep /edges/{first}."),
            ));
            continue;
        }
        seen.insert(endpoints, e);
        let mut wire = [(0, 0); 2];
        for (end, field, endpoint) in [(0, "from", &edge.from), (1, "to", &edge.to)] {
            let path = format!("/edges/{e}/{field}");
            // Validation has already checked the node and any named port.
            let (id, port) = endpoint.split_once('.').unwrap_or((endpoint, ""));
            let node = nodes[id];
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
            wired.insert((node, p));
        }
        wires.push(wire);
    }
    for (i, node) in spec.nodes.iter().enumerate() {
        for (p, port) in ports[i].iter().enumerate() {
            if !wired.contains(&(i, p)) {
                let id = &node.id;
                let message = format!("Pin '{id}.{port}' has no wire, so '{id}' is dangling.");
                let fix = if node.kind == "ground"
                    && let Some(&source) = batteries.first()
                {
                    format!(
                        "Connect '{id}.gnd' to '{}.negative'.",
                        spec.nodes[source].id
                    )
                } else {
                    format!(
                        "Add an edge from '{id}.{port}' to a different part on the path through the load."
                    )
                };
                issues.push(unsupported(format!("/nodes/{i}"), message, &fix));
            }
        }
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    // Pins joined by wires are one electrical point, a net, named after its lowest pin.
    fn root(parent: &[usize], mut pin: usize) -> usize {
        while parent[pin] != pin {
            pin = parent[pin];
        }
        pin
    }
    let mut parent: Vec<usize> = (0..2 * spec.nodes.len()).collect();
    for [a, b] in &wires {
        let [a, b] = [a, b].map(|&(node, port)| root(&parent, 2 * node + port));
        parent[a.max(b)] = a.min(b);
    }
    let nets = (0..parent.len()).map(|pin| root(&parent, pin)).collect();
    let battery = batteries[0];
    Ok(Circuit {
        ports,
        wires,
        battery,
        nets,
    })
}

type Link = ([usize; 2], Tree);

/// Merge parts in series and in parallel until one block joins the battery's two nets.
fn reduce(spec: &DiagramSpec, circuit: &Circuit) -> Result<Tree, Vec<Issue>> {
    let battery = circuit.battery;
    let ends = |node: usize| [circuit.net((node, 0)), circuit.net((node, 1))];
    let [pos, neg] = ends(battery);
    let mut issues = Vec::new();
    let mut links = Vec::new();
    for (i, node) in spec.nodes.iter().enumerate() {
        if node.kind == "ground" {
            continue;
        }
        let [a, b] = ends(i);
        if a != b {
            links.extend((i != battery).then_some(([a, b], Tree::Part(i, 0))));
            continue;
        }
        let message = format!("Wires join both pins of '{}', so it is shorted.", node.id);
        let fix = format!(
            "Break the wire path between '{}.{}' and '{}.{}' so the two pins are on different nets.",
            node.id, circuit.ports[i][0], node.id, circuit.ports[i][1]
        );
        issues.push(unsupported(format!("/nodes/{i}"), message, &fix));
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    // Every pin is wired, so N wires for N two-pin parts means exactly one wire per pin.
    if circuit.wires.len() == links.len() + 1 {
        let mut peer = vec![(0, 0); 2 * spec.nodes.len()];
        for &[a, b] in &circuit.wires {
            peer[2 * a.0 + a.1] = b;
            peer[2 * b.0 + b.1] = a;
        }
        let mut parts = Vec::with_capacity(links.len());
        let mut pin = peer[2 * battery];
        while pin.0 != battery {
            parts.push(Tree::Part(pin.0, pin.1));
            pin = peer[2 * pin.0 + (1 - pin.1)];
        }
        if parts.len() == links.len() {
            return Ok(Tree::Series(parts));
        }
    }
    while merge_parallel(&mut links) || merge_series(&mut links, [pos, neg]) {}
    let spans = |e: &[usize; 2]| e.contains(&pos) && e.contains(&neg);
    if let [(e, tree)] = &links[..]
        && spans(e)
    {
        return Ok(if e[0] == pos {
            tree.clone()
        } else {
            tree.clone().flip()
        });
    }
    let mut stuck = Vec::new();
    links
        .iter()
        .filter(|(e, _)| !spans(e))
        .for_each(|(_, tree)| tree.parts(&mut stuck));
    stuck.sort();
    let names: Vec<_> = stuck
        .iter()
        .map(|&(i, _)| spec.nodes[i].id.as_str())
        .collect();
    let id = &spec.nodes[battery].id;
    let message = format!(
        "Parts {} are not in series or in parallel between the battery's pins \
         (a bridge, a dead end or a separate loop).",
        names.join(", ")
    );
    let fix = format!(
        "Disconnect any cross-links or isolated loops involving {}. Reconnect these parts as a chain or independent parallel branches between '{id}.{}' and '{id}.{}'.",
        names.join(", "),
        circuit.ports[battery][0],
        circuit.ports[battery][1]
    );
    let path = format!("/nodes/{}", stuck.first().map_or(battery, |pin| pin.0));
    Err(vec![unsupported(path, message, &fix)])
}

/// Join two blocks between the same pair of nets.
fn merge_parallel(links: &mut Vec<Link>) -> bool {
    for j in 1..links.len() {
        for i in 0..j {
            let ([a, b], [c, d]) = (links[i].0, links[j].0);
            if [a, b] == [c, d] || [a, b] == [d, c] {
                let (_, tree) = links.remove(j);
                let tree = if a == c { tree } else { tree.flip() };
                let first = std::mem::replace(&mut links[i].1, Tree::Series(Vec::new()));
                links[i].1 = first.join(tree, true);
                return true;
            }
        }
    }
    false
}

/// Join two blocks that meet at a net with nothing else on it.
fn merge_series(links: &mut Vec<Link>, terminals: [usize; 2]) -> bool {
    let mut at = BTreeMap::<usize, Vec<usize>>::new();
    for (i, (ends, _)) in links.iter().enumerate() {
        ends.iter()
            .for_each(|&net| at.entry(net).or_default().push(i));
    }
    for (net, found) in at {
        let &[i, j] = &found[..] else { continue };
        let other = |k: usize| links[k].0[usize::from(links[k].0[0] == net)];
        let (u, w) = (other(i), other(j));
        if terminals.contains(&net) || u == w {
            continue;
        }
        let (ej, tj) = links.remove(j);
        let (ei, ti) = links.remove(i);
        let ti = if ei[1] == net { ti } else { ti.flip() };
        let tj = if ej[0] == net { tj } else { tj.flip() };
        links.insert(i, ([u, w], ti.join(tj, false)));
        return true;
    }
    false
}

fn snap(value: f64) -> f64 {
    (value / GRID).round() * GRID
}

/// Position of the k-th of `count` parts spread evenly along a side of `length`.
fn spread(k: usize, count: usize, length: f64) -> f64 {
    snap(length * (k + 1) as f64 / (count + 1) as f64)
}

fn place(spec: &DiagramSpec, circuit: &Circuit, tree: &Tree) -> ResolvedLayout {
    let mut sheet = Sheet {
        spec,
        circuit,
        nodes: BTreeMap::new(),
    };
    let routes = if tree.has_parallel() {
        sheet.ladder(tree)
    } else {
        let mut parts = Vec::new();
        tree.parts(&mut parts);
        sheet.series_loop(&parts)
    };
    ResolvedLayout {
        version: Version::Draft1,
        spec: spec.clone(),
        geometry: Geometry::Plane(Scene {
            nodes: sheet.nodes,
            routes,
        }),
    }
}

struct Sheet<'a> {
    spec: &'a DiagramSpec,
    circuit: &'a Circuit,
    nodes: BTreeMap<String, Placement<Point>>,
}

impl Sheet<'_> {
    /// Place a part centred at `center`, running along `d` from its entry pin.
    /// Returns the entry and exit pin positions.
    fn put(&mut self, (node, entry): Pin, d: Point, center: Point) -> [Point; 2] {
        let along = |t: f64| [center[0] + d[0] * t, center[1] + d[1] * t];
        let [half_x, half_y] = [d[0], d[1]].map(|t| if t == 0.0 { HALF_SHORT } else { HALF_LONG });
        let names = self.circuit.ports[node];
        let [arrive, leave] = [along(-HALF_LONG), along(HALF_LONG)];
        let placement = Placement {
            min: [center[0] - half_x, center[1] - half_y],
            max: [center[0] + half_x, center[1] + half_y],
            ports: BTreeMap::from([
                (names[entry].clone(), arrive),
                (names[1 - entry].clone(), leave),
            ]),
        };
        self.nodes
            .insert(self.spec.nodes[node].id.clone(), placement);
        [arrive, leave]
    }

    /// A plain series loop: parts clockwise over the top, right and bottom sides.
    fn series_loop(&mut self, parts: &[Pin]) -> Vec<Vec<Point>> {
        let battery = self.circuit.battery;
        let count = parts.len();
        let right = if count >= 2 { (count / 3).max(1) } else { 0 };
        let top = (count - right).div_ceil(2);
        let bottom = count - right - top;
        // Horizontal labels sit above the wire. Leave a gap between
        // neighbours and keep the bottom row clear of both corner wires.
        let pitch = parts
            .iter()
            .enumerate()
            .filter(|(i, _)| *i < top || *i >= top + right)
            .map(|(_, &(node, _))| {
                label_width(&part_label(&self.spec.nodes[node])) + 2.0 * LABEL_GAP
            })
            .fold(SLOT, f64::max);
        let width = if top.max(bottom) == 1 {
            (pitch / (2.0 * GRID)).ceil() * 2.0 * GRID
        } else {
            (pitch / GRID).ceil() * GRID * (top.max(bottom) + 1) as f64
        };
        let width = width.max(column_width(self.spec, battery) + SLOT);
        let height = SLOT * (right.max(1) + 1) as f64;
        let corners = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];

        // Each pin's position and the loop side it lies on.
        let mut pins = BTreeMap::new();
        let mut put_on = |sheet: &mut Self, pin: Pin, side: usize, center: Point| {
            let [arrive, leave] = sheet.put(pin, TRAVEL[side], center);
            pins.insert(pin, (arrive, side));
            pins.insert((pin.0, 1 - pin.1), (leave, side));
        };
        put_on(self, (battery, 1), 0, [0.0, snap(height / 2.0)]);
        for (i, &pin) in parts.iter().enumerate() {
            let (side, center) = if i < top {
                (1, [spread(i, top, width), 0.0])
            } else if i < top + right {
                (2, [width, spread(i - top, right, height)])
            } else {
                (3, [width - spread(i - top - right, bottom, width), height])
            };
            put_on(self, pin, side, center);
        }
        // The loop ends on the battery's lower pin, after the bottom-left corner.
        pins.entry((battery, 1)).and_modify(|(_, side)| *side = 4);

        // Each net joins the pin the loop leaves to the pin it reaches next.
        let mut by_net = BTreeMap::new();
        let mut from = (battery, 0);
        for &to in parts.iter().chain(&[(battery, 1)]) {
            let ((start, start_side), (end, end_side)) = (pins[&from], pins[&to]);
            let mut route = vec![start];
            route.extend_from_slice(&corners[start_side..end_side]);
            route.push(end);
            by_net.insert(self.circuit.net(from), (from, route));
            from = (to.0, 1 - to.1);
        }
        let route = |&[a, _]: &[Pin; 2]| {
            let (first, route) = &by_net[&self.circuit.net(a)];
            let mut route = route.clone();
            if *first != a {
                route.reverse();
            }
            route
        };
        self.circuit.wires.iter().map(route).collect()
    }

    /// Place a rail from the battery outwards and return the first free rung axis.
    /// On the bottom rail we visit parts in reverse, with their entry pins on the right.
    fn rail<'a>(
        &mut self,
        pins: &mut BTreeMap<Pin, (Point, Point)>,
        parts: impl Iterator<Item = &'a Tree>,
        direction: Point,
        y: f64,
    ) -> f64 {
        let mut x = column_width(self.spec, self.circuit.battery);
        for part in parts {
            let &Tree::Part(node, entry) = part else {
                unreachable!("series blocks are flattened")
            };
            let extra = ((column_width(self.spec, node) - SLOT) / (2.0 * GRID)).ceil() * GRID;
            x += extra;
            let ends = self.put((node, entry), direction, [x, y]);
            x += SLOT + extra;
            pins.insert((node, entry), (ends[0], ends[0]));
            pins.insert((node, 1 - entry), (ends[1], ends[1]));
        }
        x
    }

    /// Keep the first through last parallel blocks upright, including any parts
    /// between them. The outer series parts occupy the outgoing and return rails.
    fn ladder(&mut self, tree: &Tree) -> Vec<Vec<Point>> {
        let items = match tree {
            Tree::Series(items) => items.as_slice(),
            tree => std::slice::from_ref(tree),
        };
        let parallel = |t: &Tree| matches!(t, Tree::Parallel(_));
        let first = items
            .iter()
            .position(parallel)
            .expect("ladder has a parallel block");
        let last = items.iter().rposition(parallel).unwrap();
        let rungs = &items[first..=last];
        let height = rungs.iter().map(Tree::height).sum();

        // Each pin's position and the point where it meets its net's rail.
        let mut pins = BTreeMap::new();
        let top = self.rail(&mut pins, items[..first].iter(), TRAVEL[1], 0.0);
        let bottom = self.rail(&mut pins, items[last + 1..].iter().rev(), TRAVEL[3], height);
        let x = top.max(bottom);
        let mut y = 0.0;
        for block in rungs {
            let end = y + block.height();
            self.upright(&mut pins, block, x, [y, end]);
            y = end;
        }
        let battery = self.circuit.battery;
        let [low, high] = self.put((battery, 1), TRAVEL[0], [0.0, snap(height / 2.0)]);
        pins.insert((battery, 1), (low, [0.0, height]));
        pins.insert((battery, 0), (high, [0.0, 0.0]));

        // Pin, along its stub to the rail, along the rail, and up the other stub.
        let route = |&[a, b]: &[Pin; 2]| {
            let ((pa, fa), (pb, fb)) = (pins[&a], pins[&b]);
            let mut route: Vec<Point> = Vec::new();
            for point in [pa, fa, fb, pb] {
                if route.last() == Some(&point) {
                    continue;
                }
                if let [.., p, q] = route[..]
                    && (p[0] == q[0] && q[0] == point[0] || p[1] == q[1] && q[1] == point[1])
                {
                    route.pop();
                }
                route.push(point);
            }
            route
        };
        self.circuit.wires.iter().map(route).collect()
    }

    /// Draw a block upright on centre line `x`, between rails at `top` and `bottom`.
    fn upright(
        &mut self,
        pins: &mut BTreeMap<Pin, (Point, Point)>,
        tree: &Tree,
        x: f64,
        [top, bottom]: [f64; 2],
    ) {
        match tree {
            &Tree::Part(node, entry) => {
                let [arrive, leave] =
                    self.put((node, entry), TRAVEL[2], [x, snap((top + bottom) / 2.0)]);
                pins.insert((node, entry), (arrive, [x, top]));
                pins.insert((node, 1 - entry), (leave, [x, bottom]));
            }
            Tree::Series(items) => {
                let mut y = top;
                for (i, item) in items.iter().enumerate() {
                    let end = if i + 1 == items.len() {
                        bottom
                    } else {
                        y + item.height()
                    };
                    self.upright(pins, item, x, [y, end]);
                    y = end;
                }
            }
            Tree::Parallel(items) => {
                let mut axis = x;
                for item in items {
                    self.upright(pins, item, axis, [top, bottom]);
                    axis += item.rung_width(self.spec);
                }
            }
        }
    }
}
