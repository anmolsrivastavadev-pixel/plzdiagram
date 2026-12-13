//! Extend the return net below the circuit without adding synthetic spec edges.
use super::{
    Circuit, DiagramSpec, GRID, Geometry, HALF_SHORT, Placement, Point, ResolvedLayout, Tree,
    column_width, place,
};
use std::collections::BTreeMap;

pub(super) fn place_with_references(
    spec: &DiagramSpec,
    mut circuit: Circuit,
    tree: &Tree,
) -> ResolvedLayout {
    let is_ground = |index: usize| spec.nodes[index].kind == "ground";
    if !spec.nodes.iter().any(|node| node.kind == "ground") {
        return place(spec, &circuit, tree);
    }

    // Reduction checked that these taps are on the battery's return net.
    // Route them to that terminal first so a wire from any return pin
    // follows the existing rail, including any corners around a series loop.
    let negative = (circuit.battery, 1);
    let mut taps = Vec::new();
    for (index, wire) in circuit.wires.iter_mut().enumerate() {
        if wire.iter().any(|pin| is_ground(pin.0)) {
            taps.push((index, *wire));
            for pin in wire {
                if is_ground(pin.0) {
                    *pin = negative;
                }
            }
        }
    }
    let mut layout = place(spec, &circuit, tree);
    let Geometry::Plane(scene) = &mut layout.geometry else {
        unreachable!()
    };
    let bottom = scene
        .routes
        .iter()
        .flatten()
        .map(|p| p[1])
        .fold(0., f64::max);
    let rail = bottom + GRID;
    let mut x = 0.;
    for (index, node) in spec.nodes.iter().enumerate().filter(|(i, _)| is_ground(*i)) {
        let y = rail + GRID;
        scene.nodes.insert(
            node.id.clone(),
            Placement {
                min: [x - HALF_SHORT, y],
                max: [x + HALF_SHORT, y + 2. * GRID],
                ports: BTreeMap::from([("gnd".into(), [x, y])]),
            },
        );
        x += column_width(spec, index);
    }
    let pin = |i: usize| scene.nodes[&spec.nodes[i].id].ports["gnd"];
    let source = scene.nodes[&spec.nodes[circuit.battery].id].ports["negative"];
    for (index, [a, b]) in taps {
        let route = &mut scene.routes[index];
        if is_ground(a.0) && is_ground(b.0) {
            let (p, q) = (pin(a.0), pin(b.0));
            *route = vec![p, [p[0], rail], [q[0], rail], q];
            continue;
        }
        let reverse = is_ground(a.0);
        let (from, ground) = if reverse { (b, a) } else { (a, b) };
        let end = pin(ground.0);
        if from == negative {
            *route = vec![source];
        } else {
            if reverse {
                route.reverse();
            }
            // Finish at the bottom-left corner instead of backtracking
            // from the source through the vertical return wire.
            route.pop();
        }
        extend(route, [0., rail]);
        extend(route, [end[0], rail]);
        extend(route, end);
        if reverse {
            route.reverse();
        }
    }
    layout
}

fn extend(route: &mut Vec<Point>, next: Point) {
    if route.last() == Some(&next) {
        return;
    }
    if let [.., p, q] = route.as_slice()
        && (0..2).any(|axis| p[axis] == q[axis] && q[axis] == next[axis])
    {
        route.pop();
    }
    route.push(next);
}
