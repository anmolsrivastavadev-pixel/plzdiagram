//! Series-loop layout: the battery stands upright on the left edge and the
//! other parts sit clockwise around a rectangle on a fixed grid, joined by
//! right-angle wires. Pins joined by wires form nets, and the parts are reduced to a
//! series/parallel tree; parallel branches are recognised but not drawn yet.

use std::collections::BTreeMap;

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
    /// The net of each pin, at index `2 * node + port`.
    nets: Vec<usize>,
    /// One issue per pin with a second wire: reported if the circuit has parallel branches.
    branches: Vec<Issue>,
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
}

/// Lay out a circuit that is a single series loop around one battery.
pub fn layout(spec: &DiagramSpec) -> Result<ResolvedLayout, Vec<Issue>> {
    let issues = crate::validate(spec);
    if !issues.is_empty() {
        return Err(issues);
    }
    let circuit = connect(spec)?;
    let tree = reduce(spec, &circuit)?;
    if tree.has_parallel() {
        return Err(circuit.branches);
    }
    Ok(place(spec, &circuit, &tree))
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
/// Pins with a second wire are kept aside in `branches`.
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
    let mut branches = Vec::new();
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
                "Connect two different pins or remove this wire.",
            ));
            continue;
        }
        if let Some(first) = seen.get(&endpoints) {
            issues.push(unsupported(
                format!("/edges/{e}"),
                format!("This wire repeats the connection at /edges/{first}."),
                "Remove the repeated wire.",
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
            if let Some(first) = first_use.get(&(node, p)) {
                let message = format!(
                    "Pin '{id}.{port}' is already wired at {first}: a branch. Parallel branches \
                     are recognised but not drawn yet."
                );
                branches.push(unsupported(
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
        branches,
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
        let [a, b] = ends(i);
        if a != b {
            links.extend((i != battery).then_some(([a, b], Tree::Part(i, 0))));
            continue;
        }
        let message = format!("Wires join both pins of '{}', so it is shorted.", node.id);
        let fix = "Remove the wire that joins its pins, or put a part between them.";
        issues.push(unsupported(format!("/nodes/{i}"), message, fix));
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    // Every pin is wired, so N wires for N two-pin parts means exactly one wire per pin.
    if circuit.wires.len() == spec.nodes.len() {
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
        "Rewire them so every path runs from '{id}.{}' to '{id}.{}' through parts in series \
         or in parallel.",
        circuit.ports[battery][0], circuit.ports[battery][1]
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
    let mut parts = Vec::new();
    tree.parts(&mut parts);
    let routes = sheet.series_loop(&parts);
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
        let width = SLOT * (top.max(bottom) + 1) as f64;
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
}
