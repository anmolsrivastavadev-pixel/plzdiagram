use plzdiagram_core::{DiagramSpec, Geometry, Scene};
use plzdiagram_domains::electrical::layout::layout;

/// Build a spec from "id:type ..." parts and "from-to ..." wires.
fn circuit(parts: &str, wires: &str) -> DiagramSpec {
    let node = |part: &str| {
        let (id, kind) = part.split_once(':').unwrap();
        format!(r#"{{"id":"{id}","type":"{kind}"}}"#)
    };
    let edge = |wire: &str| {
        let (from, to) = wire.split_once('-').unwrap();
        format!(r#"{{"from":"{from}","to":"{to}"}}"#)
    };
    let list = |text: &str, item: &dyn Fn(&str) -> String| {
        text.split_whitespace()
            .map(item)
            .collect::<Vec<_>>()
            .join(",")
    };
    let (nodes, edges) = (list(parts, &node), list(wires, &edge));
    let json = format!(r#"{{"domain":"electrical","nodes":[{nodes}],"edges":[{edges}]}}"#);
    serde_json::from_str(&json).unwrap()
}

fn pin(scene: &Scene<[f64; 2]>, endpoint: &str) -> [f64; 2] {
    let (id, port) = endpoint.split_once('.').unwrap();
    scene.nodes[id].ports[port]
}

/// Lay out a series loop and check every geometric promise the layout makes.
fn check(spec: &DiagramSpec) {
    let result = layout(spec).unwrap_or_else(|issues| panic!("{issues:#?}"));
    let Geometry::Plane(scene) = &result.geometry else {
        panic!("expected a 2d scene");
    };

    assert_eq!(scene.nodes.len(), spec.nodes.len());
    assert!(spec.nodes.iter().all(|n| scene.nodes.contains_key(&n.id)));

    let boxes: Vec<_> = scene.nodes.iter().collect();
    for (i, (a_id, a)) in boxes.iter().enumerate() {
        assert!(a.min[0] < a.max[0] && a.min[1] < a.max[1]);
        for (b_id, b) in &boxes[i + 1..] {
            let apart = a.max[0] <= b.min[0]
                || b.max[0] <= a.min[0]
                || a.max[1] <= b.min[1]
                || b.max[1] <= a.min[1];
            assert!(apart, "{a_id} and {b_id} overlap");
        }
    }

    assert_eq!(scene.routes.len(), spec.edges.len());
    for (edge, route) in spec.edges.iter().zip(&scene.routes) {
        assert!(route.len() >= 2, "wire needs two points");
        assert_eq!(route.first(), Some(&pin(scene, &edge.from)));
        assert_eq!(route.last(), Some(&pin(scene, &edge.to)));
        for segment in route.windows(2) {
            let [a, b] = [segment[0], segment[1]];
            assert_ne!(a, b, "zero-length segment in {route:?}");
            assert!(
                a[0] == b[0] || a[1] == b[1],
                "diagonal segment in {route:?}"
            );
        }
    }

    let battery = spec.nodes.iter().find(|n| n.kind == "battery").unwrap();
    let battery_right = scene.nodes[&battery.id].max[0];
    for (id, placement) in &scene.nodes {
        assert!(
            id == &battery.id || placement.min[0] >= battery_right,
            "{id} is left of the battery"
        );
    }

    let again = layout(spec).unwrap();
    assert_eq!(format!("{result:?}"), format!("{again:?}"));
}

#[test]
fn three_part_loop() {
    check(&circuit(
        "B1:battery R1:resistor D1:led",
        "B1.positive-R1.a R1.b-D1.anode D1.cathode-B1.negative",
    ));
}

#[test]
fn four_part_loop_with_edges_in_any_order_and_direction() {
    check(&circuit(
        "D1:led R1:resistor B1:battery R2:resistor",
        "B1.negative-D1.cathode R1.a-B1.positive D1.anode-R2.b R2.a-R1.b",
    ));
}

#[test]
fn example_is_a_series_loop() {
    let spec = serde_json::from_str(include_str!(
        "../../../examples/electrical/series-loop.json"
    ));
    check(&spec.unwrap());
}

#[test]
fn circuits_that_are_not_one_series_loop_are_rejected() {
    let parts = "B1:battery R1:resistor D1:led R2:resistor";
    let cases = [
        (
            circuit(parts, "B1.positive-R1.a R1.b-B1.negative"),
            "/nodes/2",
        ),
        (
            circuit(
                "B1:battery R1:resistor B2:battery",
                "B1.positive-R1.a R1.b-B1.negative B2.positive-B2.negative",
            ),
            "/nodes/2",
        ),
    ];
    for (spec, path) in cases {
        let issues = layout(&spec).unwrap_err();
        let first = (issues[0].code, issues[0].path.as_str());
        assert_eq!(first, ("unsupported_topology", path), "{issues:#?}");
        assert!(issues.iter().all(|i| i.code == "unsupported_topology"));
        assert!(issues.iter().all(|i| {
            i.hint
                .contains("Only series-parallel circuits are supported")
        }));
    }
}

#[test]
fn a_part_type_outside_the_catalog_is_an_unknown_component() {
    let spec = circuit("B1:battery X1:widget", "B1.positive-X1 X1-B1.negative");
    let issues = layout(&spec).unwrap_err();
    let issue = issues
        .iter()
        .find(|i| i.code == "unknown_component")
        .unwrap_or_else(|| panic!("{issues:#?}"));
    assert_eq!(issue.path, "/nodes/1/type");
    assert!(issue.hint.contains("battery"));
}

#[test]
fn redundant_wires_are_rejected_in_both_directions() {
    for (extra, path) in [
        ("R.a-R.a", "/edges/2/to"),
        ("B.positive-R.a", "/edges/2"),
        ("R.a-B.positive", "/edges/2"),
    ] {
        let spec = circuit(
            "B:battery R:resistor",
            &format!("B.positive-R.a R.b-B.negative {extra}"),
        );
        let issues = layout(&spec).unwrap_err();
        assert_eq!(issues.len(), 1);
        assert_eq!(
            (issues[0].code, issues[0].path.as_str()),
            ("unsupported_topology", path)
        );
    }
}

#[test]
fn series_walk_does_not_drop_a_disconnected_loop() {
    let spec = circuit(
        "B:battery R:resistor X:resistor Y:resistor",
        "B.positive-R.a R.b-B.negative X.a-Y.b Y.a-X.b",
    );
    assert_eq!(layout(&spec).unwrap_err()[0].path, "/nodes/2");
}

#[test]
fn long_series_loop_keeps_all_parts_and_routes() {
    use std::fmt::Write;
    let mut parts = String::from("B:battery");
    let mut wires = String::from("B.positive-R0.a");
    for i in 0..1000 {
        write!(parts, " R{i}:resistor").unwrap();
        if i > 0 {
            write!(wires, " R{}.b-R{i}.a", i - 1).unwrap();
        }
    }
    wires.push_str(" R999.b-B.negative");
    let Geometry::Plane(scene) = layout(&circuit(&parts, &wires)).unwrap().geometry else {
        panic!()
    };
    assert_eq!(scene.nodes.len(), 1001);
    assert_eq!(scene.routes.len(), 1001);
    assert!(scene.routes.iter().all(|r| r.len() >= 2));
}

#[test]
fn unequal_row_counts_keep_one_grid_pitch_per_side() {
    let spec = circuit(
        "B:battery A:resistor C:resistor D:resistor E:resistor F:resistor G:resistor H:resistor \
        I:resistor J:resistor K:resistor L:resistor M:resistor N:resistor",
        "B.positive-A.a A.b-C.a C.b-D.a D.b-E.a E.b-F.a F.b-G.a G.b-H.a H.b-I.a I.b-J.a \
        J.b-K.a K.b-L.a L.b-M.a M.b-N.a N.b-B.negative",
    );
    let Geometry::Plane(scene) = layout(&spec).unwrap().geometry else {
        panic!()
    };
    // Four parts share the bottom side opposite a row of five.
    let x = ["K", "L", "M", "N"].map(|id| scene.nodes[id].ports["a"][0]);
    assert!(x[0] > x[1]);
    let right_rail = scene.nodes["G"].ports["a"][0];
    let center = |id: &str| {
        let part = &scene.nodes[id];
        (part.min[0] + part.max[0]) / 2.
    };
    assert_eq!(center("K") + center("N"), right_rail);
    assert_eq!(center("D") * 2., right_rail);
    assert_eq!(x[0] - x[1], x[1] - x[2]);
    assert_eq!(x[1] - x[2], x[2] - x[3]);
    for node in scene.nodes.values() {
        for coord in node.min.into_iter().chain(node.max) {
            assert_eq!(coord % 10., 0.);
        }
        assert!(node.ports.values().flatten().all(|v| v % 20. == 0.));
    }
    assert!(
        scene
            .routes
            .iter()
            .flatten()
            .flatten()
            .all(|v| v % 20. == 0.)
    );
}

#[test]
fn multiple_sources_preserve_both_orientations_in_one_loop() {
    for (entry, exit) in [("positive", "negative"), ("negative", "positive")] {
        let spec = circuit(
            "B1:battery R1:resistor B2:battery",
            &format!("B1.positive-R1.a R1.b-B2.{entry} B2.{exit}-B1.negative"),
        );
        check(&spec);
        let Geometry::Plane(scene) = layout(&spec).unwrap().geometry else {
            panic!()
        };
        let source = &scene.nodes["B2"];
        assert!(source.ports[entry][1] < source.ports[exit][1]);
    }
}

#[test]
fn a_second_battery_can_occupy_a_parallel_rung() {
    let spec = circuit(
        "B1:battery B2:battery R:resistor",
        "B1.positive-R.a R.b-B1.negative B1.positive-B2.positive B2.negative-B1.negative",
    );
    check(&spec);
    let Geometry::Plane(scene) = layout(&spec).unwrap().geometry else {
        panic!()
    };
    assert!(scene.nodes["B2"].ports["positive"][1] < scene.nodes["B2"].ports["negative"][1]);
    assert_ne!(scene.nodes["B2"].min[0], scene.nodes["R"].min[0]);
}

#[test]
fn a_grounded_source_takes_precedence_over_node_order() {
    let spec = circuit(
        "B2:battery R:resistor B1:battery G:ground",
        "B1.positive-R.a R.b-B2.negative B2.positive-B1.negative G.gnd-B1.negative",
    );
    let result = layout(&spec).unwrap();
    result.check_geometry().unwrap();
    let Geometry::Plane(scene) = result.geometry else {
        panic!()
    };
    assert_eq!(scene.nodes["B1"].ports["negative"][0], 0.);
    assert!(scene.nodes["B2"].min[0] > 0.);
}
