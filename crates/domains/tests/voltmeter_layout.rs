use plzdiagram_core::{DiagramSpec, Geometry};
use plzdiagram_domains::electrical::layout::layout;

#[test]
fn voltage_probe_is_offset_and_centered_across_the_measured_path() {
    let mut spec: DiagramSpec =
        serde_json::from_str(include_str!("../../../examples/electrical/meters.json")).unwrap();
    // The meter should be on the outside, independent of reduction order.
    for _ in 0..2 {
        let result = layout(&spec).unwrap();
        result.check_geometry().unwrap();
        let Geometry::Plane(scene) = result.geometry else {
            panic!()
        };
        let [upper, lower, probe] = ["R1", "R2", "V1"].map(|id| &scene.nodes[id]);
        assert!(probe.min[0] > upper.max[0].max(lower.max[0]));
        assert_eq!(probe.min[1] + probe.max[1], upper.min[1] + lower.max[1]);
        assert!(probe.ports["positive"][1] < probe.ports["negative"][1]);
        assert_eq!(scene.routes[4][1][1], 0.0);
        assert!(scene.routes[5][1][1] > lower.max[1]);
        spec.nodes.reverse();
    }
}

#[test]
fn probe_across_one_part_follows_its_polarity_and_stays_beside_it() {
    let spec = serde_json::from_value(serde_json::json!({
        "domain":"electrical",
        "nodes":[
            {"id":"V","type":"voltmeter","props":{"across":["R"]}},
            {"id":"B","type":"battery"},
            {"id":"R","type":"resistor"}
        ],
        "edges":[
            {"from":"B.positive","to":"R.a"},
            {"from":"R.b","to":"B.negative"},
            {"from":"V.positive","to":"R.b"},
            {"from":"R.a","to":"V.negative"}
        ]
    }))
    .unwrap();
    let result = layout(&spec).unwrap();
    result.check_geometry().unwrap();
    let Geometry::Plane(scene) = result.geometry else {
        panic!()
    };
    let [load, probe] = ["R", "V"].map(|id| &scene.nodes[id]);
    assert!(probe.min[0] > load.max[0]);
    assert_eq!(load.ports["a"][1], probe.ports["negative"][1]);
    assert_eq!(load.ports["b"][1], probe.ports["positive"][1]);
}
