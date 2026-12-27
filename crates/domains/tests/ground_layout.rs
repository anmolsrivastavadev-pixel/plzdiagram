use plzdiagram_core::{DiagramSpec, Geometry};
use plzdiagram_domains::electrical::layout::layout;
use serde_json::json;

fn add_ground(spec: &mut DiagramSpec, id: &str, other: &str, reversed: bool) {
    spec.nodes
        .push(serde_json::from_value(json!({"id":id,"type":"ground"})).unwrap());
    let pin = format!("{id}.gnd");
    let (from, to) = if reversed {
        (other, pin.as_str())
    } else {
        (pin.as_str(), other)
    };
    spec.edges
        .push(serde_json::from_value(json!({"from":from,"to":to})).unwrap());
}

#[test]
fn ground_taps_share_a_rail_below_the_loads() {
    for (json, return_pin) in [
        (
            include_str!("../../../examples/electrical/series-loop.json"),
            "D1.cathode",
        ),
        (
            include_str!("../../../examples/electrical/parallel.json"),
            "D1.cathode",
        ),
        (
            include_str!("../../../examples/electrical/wheatstone-bridge.json"),
            "R4.b",
        ),
    ] {
        let mut spec: DiagramSpec = serde_json::from_str(json).unwrap();
        add_ground(&mut spec, "G1", "B1.negative", false);
        add_ground(&mut spec, "G2", return_pin, true);
        add_ground(&mut spec, "G3", "G2.gnd", false);
        let result = layout(&spec).unwrap();
        result.check_geometry().unwrap();
        let Geometry::Plane(scene) = result.geometry else {
            panic!()
        };
        let [a, b, c] = ["G1", "G2", "G3"].map(|id| &scene.nodes[id]);
        assert!(a.max[0] < b.min[0] && b.max[0] < c.min[0]);
        assert_eq!(a.min[1], b.min[1]);
        assert_eq!(b.min[1], c.min[1]);
        let rail = scene.routes.last().unwrap()[1][1];
        for part in spec.nodes.iter().filter(|n| n.kind != "ground") {
            assert!(scene.nodes[&part.id].max[1] < rail);
        }
        assert!(rail < a.min[1]);
        let second = &scene.routes[scene.routes.len() - 2];
        assert!(second.contains(&[a.ports["gnd"][0], rail]));
        assert!(second.contains(&[b.ports["gnd"][0], rail]));
        for route in scene.routes {
            for pair in route.windows(2) {
                assert_ne!(pair[0], pair[1]);
                assert!(pair[0][0] == pair[1][0] || pair[0][1] == pair[1][1]);
            }
        }
    }
}

#[test]
fn distinct_nets_cannot_be_silently_joined_by_a_ground_rail() {
    let mut spec = serde_json::from_str(include_str!(
        "../../../examples/electrical/series-loop.json"
    ))
    .unwrap();
    add_ground(&mut spec, "G1", "B1.negative", false);
    add_ground(&mut spec, "G2", "B1.positive", true);
    let issue = &layout(&spec).unwrap_err()[0];
    assert_eq!(issue.code, "unsupported_topology");
    assert_eq!(issue.path, "/nodes/4");
    assert!(issue.message.contains("G2"));
    assert!(issue.hint.contains("B1.negative"));
}

#[test]
fn a_ground_can_be_the_return_junction_itself() {
    let mut spec: DiagramSpec = serde_json::from_str(include_str!(
        "../../../examples/electrical/series-loop.json"
    ))
    .unwrap();
    spec.edges.pop();
    add_ground(&mut spec, "G", "B1.negative", true);
    spec.edges
        .push(serde_json::from_value(json!({"from":"G.gnd","to":"D1.cathode"})).unwrap());
    let diagram = layout(&spec).unwrap();
    diagram.check_geometry().unwrap();
}
