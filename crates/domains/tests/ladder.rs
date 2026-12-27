use std::{env, fs};

use plzdiagram_core::{DiagramSpec, ExportFormat, Exporter, Geometry, Scene};
use plzdiagram_domains::electrical::{layout::layout, svg::SvgExporter};

/// Build a spec from "id:type ..." parts and "from-to ..." wires.
fn circuit(parts: &str, wires: &str) -> DiagramSpec {
    let list = |text: &str, keys: [&str; 2], split: char| {
        let item = |pair: &str| {
            let (a, b) = pair.split_once(split).unwrap();
            format!(r#"{{"{}":"{a}","{}":"{b}"}}"#, keys[0], keys[1])
        };
        text.split_whitespace()
            .map(item)
            .collect::<Vec<_>>()
            .join(",")
    };
    let nodes = list(parts, ["id", "type"], ':');
    let edges = list(wires, ["from", "to"], '-');
    let json = format!(r#"{{"domain":"electrical","nodes":[{nodes}],"edges":[{edges}]}}"#);
    serde_json::from_str(&json).unwrap()
}

/// Lay out a circuit and check every geometric promise the layout makes.
fn check(spec: &DiagramSpec) -> Scene<[f64; 2]> {
    let result = layout(spec).unwrap_or_else(|issues| panic!("{issues:#?}"));
    result.check_geometry().unwrap();
    assert_eq!(
        format!("{result:?}"),
        format!("{:?}", layout(spec).unwrap())
    );
    let Geometry::Plane(scene) = result.geometry else {
        panic!("expected a 2d scene");
    };
    assert!(spec.nodes.iter().all(|n| scene.nodes.contains_key(&n.id)));
    let boxes: Vec<_> = scene.nodes.iter().collect();
    for (i, (a_id, a)) in boxes.iter().enumerate() {
        for (b_id, b) in &boxes[i + 1..] {
            let overlap = (0..2).all(|k| a.min[k] < b.max[k] && b.min[k] < a.max[k]);
            assert!(!overlap, "{a_id} and {b_id} overlap");
        }
    }
    let pin = |endpoint: &str| {
        let (id, port) = endpoint.split_once('.').unwrap();
        scene.nodes[id].ports[port]
    };
    assert_eq!(scene.routes.len(), spec.edges.len());
    for (edge, route) in spec.edges.iter().zip(&scene.routes) {
        assert!(route.len() >= 2, "wire needs two points");
        assert_eq!(route.first(), Some(&pin(&edge.from)));
        assert_eq!(route.last(), Some(&pin(&edge.to)));
        for segment in route.windows(2) {
            let [a, b] = [segment[0], segment[1]];
            assert!(
                a != b && (a[0] == b[0] || a[1] == b[1]),
                "bad segment in {route:?}"
            );
            for (id, part) in &scene.nodes {
                let span = |k: usize| a[k].min(b[k]) < part.max[k] && a[k].max(b[k]) > part.min[k];
                assert!(!(span(0) && span(1)), "{route:?} runs through {id}");
            }
        }
    }
    let battery = spec.nodes.iter().find(|n| n.kind == "battery").unwrap();
    let battery_right = scene.nodes[&battery.id].max[0];
    for (id, part) in &scene.nodes {
        assert!(
            id == &battery.id || part.min[0] >= battery_right,
            "{id} is left of the battery"
        );
    }
    scene
}

#[test]
fn two_resistors_in_parallel_are_rungs() {
    let scene = check(&circuit(
        "B1:battery R1:resistor R2:resistor",
        "B1.positive-R1.a B1.positive-R2.a R1.b-B1.negative R2.b-B1.negative",
    ));
    let [r1, r2] = ["R1", "R2"].map(|id| &scene.nodes[id]);
    assert_eq!(r1.min[1], r2.min[1], "rungs side by side");
    assert!(
        r1.max[1] - r1.min[1] > r1.max[0] - r1.min[0],
        "rungs are upright"
    );
}

#[test]
fn resistor_then_two_leds_in_parallel() {
    let json = include_str!("../../../examples/electrical/parallel.json");
    let scene = check(&serde_json::from_str(json).unwrap());
    let [r1, d1, d2] = ["R1", "D1", "D2"].map(|id| &scene.nodes[id]);
    assert!(r1.max[1] <= d1.min[1], "the resistor sits on the top rail");
    assert_eq!(d1.min[1], d2.min[1]);
}

/// Regenerate with `UPDATE_GOLDEN=1 cargo test --locked`, then look at the SVG before committing.
#[test]
fn parallel_example_matches_golden_svg() {
    let golden = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/electrical/parallel.svg"
    );
    let json = include_str!("../../../examples/electrical/parallel.json");
    let resolved = layout(&serde_json::from_str(json).unwrap()).unwrap();
    let actual = SvgExporter.export(&resolved, ExportFormat::Svg).unwrap();
    let actual = String::from_utf8(actual).unwrap();
    if env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(golden, &actual).unwrap();
    }
    let expected = fs::read_to_string(golden).expect("golden file; run with UPDATE_GOLDEN=1");
    // A Windows checkout may turn line endings into CRLF.
    assert_eq!(actual, expected.replace("\r\n", "\n"));
}

#[test]
fn parallel_pair_nested_in_a_series_chain_inside_a_parallel_block() {
    let scene = check(&circuit(
        "B1:battery R1:resistor D1:led D2:led R3:resistor R2:resistor",
        "B1.positive-R1.a B1.positive-R2.a R1.b-D1.anode R1.b-D2.anode D1.cathode-R3.a \
         D2.cathode-R3.a R3.b-B1.negative R2.b-B1.negative",
    ));
    let [r1, d1, d2, r3, r2] = ["R1", "D1", "D2", "R3", "R2"].map(|id| &scene.nodes[id]);
    assert!(
        r1.max[1] <= d1.min[1] && d1.max[1] <= r3.min[1],
        "R1, LEDs, R3 top to bottom"
    );
    assert_eq!(d1.min[1], d2.min[1]);
    assert_eq!(d1.min[1], r2.min[1], "R2 is centered on the taller rung");
}

fn wheatstone() -> DiagramSpec {
    serde_json::from_str(include_str!(
        "../../../examples/electrical/wheatstone-bridge.json"
    ))
    .unwrap()
}

#[test]
fn wheatstone_has_two_distinct_midpoints_and_a_centred_cross_resistor() {
    let spec = wheatstone();
    let scene = check(&spec);
    let [a, b, c, d, cross] = ["R1", "R2", "R3", "R4", "R5"].map(|id| &scene.nodes[id].ports);
    let [left, right] = [a["a"][0], b["a"][0]];
    let mid = cross["a"][1];
    assert_eq!(a["a"][1], b["a"][1]);
    assert_eq!(c["b"][1], d["b"][1]);
    assert_eq!([c["a"][0], d["a"][0]], [left, right]);
    assert_eq!(a["b"][1] + c["a"][1], 2. * mid);
    assert_eq!(cross["b"][1], mid);
    assert!(left < cross["a"][0] && cross["b"][0] < right);
    assert_eq!(cross["a"][0] + cross["b"][0], left + right);
    assert!(
        scene
            .routes
            .iter()
            .flatten()
            .flatten()
            .all(|v| v % 20. == 0.)
    );

    let svg = String::from_utf8(plzdiagram_domains::render_svg(&spec).unwrap()).unwrap();
    assert!(svg.contains("Wheatstone bridge"));
    assert_eq!(svg.matches("<circle ").count(), 4);
    for x in [left, right] {
        assert!(svg.contains(&format!(r#"<circle cx="{x}" cy="{mid}""#)));
    }
}

#[test]
fn bridge_placement_follows_nets_and_preserves_every_pin_orientation() {
    // Both midpoints branch at the cross resistor. The battery taps just one arm.
    let mut spec = circuit(
        "Z:resistor C:resistor B:battery D:resistor A:resistor X:resistor",
        "B.positive-A.a A.a-C.a A.b-X.a X.a-Z.a C.b-X.b X.b-D.a Z.b-D.b D.b-B.negative",
    );
    let original = check(&spec);
    spec.nodes.reverse();
    spec.edges.reverse();
    for edge in &mut spec.edges {
        std::mem::swap(&mut edge.from, &mut edge.to);
    }
    let resistors = ["A", "Z", "C", "D", "X"];
    for mask in 0..32 {
        let mut reversed = spec.clone();
        for edge in &mut reversed.edges {
            for pin in [&mut edge.from, &mut edge.to] {
                let (id, port) = pin.split_once('.').unwrap();
                if let Some(i) = resistors.iter().position(|&s| s == id)
                    && mask & (1 << i) != 0
                {
                    *pin = format!("{id}.{}", if port == "a" { "b" } else { "a" });
                }
            }
        }
        let scene = check(&reversed);
        for (i, id) in resistors.into_iter().enumerate() {
            let entry = if mask & (1 << i) == 0 { "a" } else { "b" };
            assert_eq!(scene.nodes[id].ports[entry], original.nodes[id].ports["a"]);
        }
    }
}

#[test]
fn bridge_leaves_room_for_wide_labels_on_the_cross_and_sides() {
    for i in [1, 3, 5] {
        let mut spec = wheatstone();
        spec.nodes[i].label = Some("Long resistor label".into());
        let scene = check(&spec);
        assert!(scene.nodes["R2"].min[0] - scene.nodes["R1"].max[0] > 220.);
    }
}

#[test]
fn an_extra_bridge_branch_or_shorted_battery_is_rejected() {
    let extra = circuit(
        "B1:battery R1:resistor R2:resistor R3:resistor R4:resistor R5:resistor R6:resistor",
        "B1.positive-R1.a B1.positive-R2.a R1.b-R3.a R2.b-R4.a R1.b-R5.a R5.b-R2.b \
         R3.b-B1.negative R4.b-B1.negative R1.b-R6.a R6.b-R2.b",
    );
    let mut mixed = wheatstone();
    mixed.nodes[5].kind = "lamp".into();
    let shorted = circuit(
        "B1:battery R1:resistor",
        "B1.positive-R1.a R1.b-B1.negative B1.positive-B1.negative",
    );
    for (spec, path, named) in [
        (extra, "/nodes/1", "R1, R2, R3, R4, R5, R6"),
        (mixed, "/nodes/1", "R1, R2, R3, R4, R5"),
        (shorted, "/nodes/0", "B1"),
    ] {
        let issues = layout(&spec).unwrap_err();
        let issue = &issues[0];
        assert_eq!(
            (issue.code, issue.path.as_str()),
            ("unsupported_topology", path)
        );
        assert!(issue.message.contains(named), "{issue:#?}");
        assert!(issue.hint.contains("Wheatstone bridge"));
    }
}

#[test]
fn long_labels_leave_room_before_the_next_rung() {
    let mut spec: DiagramSpec =
        serde_json::from_str(include_str!("../../../examples/electrical/parallel.json")).unwrap();
    spec.nodes[2].label = Some("Red indicator LED".into());
    let scene = check(&spec);
    let first = &scene.nodes["D1"];
    let next = &scene.nodes["D2"];
    assert!(first.max[0] + 4.0 + 170.0 < next.min[0]);
    assert_eq!(next.ports["anode"][0] % 20.0, 0.0);
}

#[test]
fn nested_rungs_reserve_space_for_ids_and_battery_labels() {
    let mut spec = circuit(
        "B:battery R:resistor long_resistor_name:resistor X:resistor Y:resistor",
        "B.positive-R.a B.positive-Y.a R.b-X.a R.b-long_resistor_name.a X.b-B.negative long_resistor_name.b-B.negative Y.b-B.negative",
    );
    spec.nodes[0].label = Some("Power supply 9V".into());
    let scene = check(&spec);
    assert!(scene.nodes["B"].max[0] + 154.0 < scene.nodes["R"].min[0]);
    assert!(scene.nodes["long_resistor_name"].max[0] + 184.0 < scene.nodes["X"].min[0]);
    assert!(scene.nodes["X"].max[0] < scene.nodes["Y"].min[0]);
}

#[test]
fn return_parts_run_right_to_left_after_parallel_rungs() {
    let scene = check(&circuit(
        "B:battery R1:resistor R2:resistor D:led R3:resistor",
        "B.positive-R1.a B.positive-R2.a R1.b-D.anode R2.b-D.anode D.cathode-R3.b R3.a-B.negative",
    ));
    let [d, r] = ["D", "R3"].map(|id| &scene.nodes[id]);
    let bottom = r.ports["a"][1];
    assert_eq!(scene.routes.last().unwrap()[1], [0.0, bottom]);
    for (id, route) in [("R1", &scene.routes[2]), ("R2", &scene.routes[3])] {
        let rung = &scene.nodes[id];
        assert!(rung.min[0] > d.max[0]);
        assert!(rung.max[1] < bottom);
        assert_eq!(route[1], [rung.ports["b"][0], bottom]);
    }
    let pins = [
        d.ports["anode"],
        d.ports["cathode"],
        r.ports["b"],
        r.ports["a"],
    ];
    assert!(pins.iter().all(|p| p[1] == bottom));
    assert!(pins.windows(2).all(|pair| pair[0][0] > pair[1][0]));
}

#[test]
fn only_the_outer_series_parts_move_to_the_rails() {
    let mut spec = circuit(
        "B:battery T:resistor A:resistor C:resistor M:resistor D:resistor E:resistor R:resistor",
        "B.positive-T.a T.b-A.a T.b-C.a A.b-M.a C.b-M.a M.b-D.a M.b-E.a D.b-R.a E.b-R.a R.b-B.negative",
    );
    spec.nodes.last_mut().unwrap().label = Some("Return resistor with a long label".into());
    let scene = check(&spec);
    let [top, first, middle, last, bottom] = ["T", "A", "M", "D", "R"].map(|id| &scene.nodes[id]);
    assert!(top.max[1] < first.min[1]);
    assert!(first.max[1] < middle.min[1] && middle.max[1] < last.min[1]);
    assert!(last.max[1] < bottom.min[1]);
    assert_eq!(middle.ports["a"][0], middle.ports["b"][0]);
    assert!(bottom.ports["a"][0] > bottom.ports["b"][0]);
    let center = (bottom.min[0] + bottom.max[0]) / 2.0;
    assert!(center + 165.0 < last.min[0]);
}

#[test]
fn short_stacks_spread_evenly_across_the_full_height() {
    let scene = check(&circuit(
        "B:battery A1:resistor A2:resistor A3:resistor A4:resistor X1:resistor X2:resistor Y1:resistor Y2:resistor Y3:resistor",
        "B.positive-A1.a A1.b-A2.a A2.b-A3.a A3.b-A4.a A4.b-B.negative \
        B.positive-X1.a X1.b-X2.a X2.b-B.negative \
        B.positive-Y1.a Y1.b-Y2.a Y2.b-Y3.a Y3.b-B.negative",
    ));
    let center = |id: &str| {
        let p = &scene.nodes[id];
        [(p.min[0] + p.max[0]) / 2., (p.min[1] + p.max[1]) / 2.]
    };
    let [x1, x2] = ["X1", "X2"].map(center);
    assert_eq!(x1[0], x2[0]);
    assert_eq!([x1[1], x2[1]], [80., 240.]);
    let [y1, y2, y3] = ["Y1", "Y2", "Y3"].map(center);
    assert_eq!(y1[0], y2[0]);
    assert_eq!(y2[0], y3[0]);
    assert_eq!(y2[1] - y1[1], y3[1] - y2[1]);
    assert_eq!(y2[1], 160.);
    assert_eq!(y1[1] % 20., 0.);
}
