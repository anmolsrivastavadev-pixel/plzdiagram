use plzdiagram_core::DiagramSpec;
use plzdiagram_domains::validate;
use serde_json::json;

fn example() -> DiagramSpec {
    serde_json::from_str(include_str!("../../../examples/electrical/meters.json")).unwrap()
}

fn expect(spec: &DiagramSpec, code: &str, path: &str) {
    let issues = validate(spec);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!((issues[0].code, issues[0].path.as_str()), (code, path));
    assert!(!issues[0].hint.is_empty());
    // The message names the meter, so an agent knows which one to fix.
    let node: usize = path.split('/').nth(2).unwrap().parse().unwrap();
    let id = &spec.nodes[node].id;
    assert!(issues[0].message.contains(&format!("'{id}'")), "{issues:?}");
}

#[test]
fn nets_are_independent_of_wire_order_and_direction() {
    let mut spec = example();
    spec.edges.reverse();
    for wire in &mut spec.edges {
        std::mem::swap(&mut wire.from, &mut wire.to);
    }
    assert!(validate(&spec).is_empty());
}

#[test]
fn voltage_path_needs_adjacent_branches_in_probe_order() {
    let mut spec = example();
    for (ids, code, path) in [
        (
            json!(["R2", "R1"]),
            "not_parallel",
            "/nodes/4/props/across/0",
        ),
        (
            json!(["R1", "B1"]),
            "not_parallel",
            "/nodes/4/props/across/1",
        ),
        (
            json!(["V1"]),
            "invalid_measurement_target",
            "/nodes/4/props/across/0",
        ),
        (
            json!(["X"]),
            "invalid_measurement_target",
            "/nodes/4/props/across/0",
        ),
    ] {
        spec.nodes[4].props.insert("across".into(), ids);
        expect(&spec, code, path);
    }
}

#[test]
fn voltage_probes_need_two_distinct_nets() {
    let mut spec = example();
    spec.edges[5].to = "A1.negative".into();
    expect(&spec, "shorted_meter", "/nodes/4");
    spec.edges.pop();
    expect(&spec, "unconnected_meter", "/nodes/4");
}

#[test]
fn ground_does_not_add_a_branch_to_a_shared_return_meter() {
    let spec = serde_json::from_value(json!({
        "domain": "electrical",
        "nodes": [
            {"id":"B","type":"battery"}, {"id":"A","type":"ammeter"},
            {"id":"R","type":"resistor"}, {"id":"S","type":"resistor"},
            {"id":"G","type":"ground"}
        ],
        "edges": [
            {"from":"B.positive","to":"R.a"}, {"from":"B.positive","to":"S.a"},
            {"from":"R.b","to":"A.positive"}, {"from":"S.b","to":"A.positive"},
            {"from":"A.negative","to":"B.negative"}, {"from":"G.gnd","to":"B.negative"}
        ]
    }))
    .unwrap();
    plzdiagram_domains::render_svg(&spec).unwrap();
}

#[test]
fn a_custom_box_is_a_step_in_the_voltage_path() {
    let mut spec = example();
    spec.nodes[3].kind = "custom".into();
    spec.nodes[3].props.clear();
    spec.edges[2].to = "R2".into();
    spec.edges[3].from = "R2".into();
    for _ in 0..2 {
        spec.nodes[4].props.insert("across".into(), json!(["R1"]));
        expect(&spec, "not_parallel", "/nodes/4/props/across");
        spec.nodes[4]
            .props
            .insert("across".into(), json!(["R1", "R2"]));
        plzdiagram_domains::render_svg(&spec).unwrap();
        spec.edges.reverse();
    }
}

#[test]
fn ammeter_cannot_bridge_a_resistor() {
    let mut spec = example();
    spec.edges[0].from = "R1.b".into();
    expect(&spec, "not_in_series", "/nodes/1");
}

#[test]
fn meter_in_series_is_not_a_parallel_voltage_measurement() {
    let mut spec = example();
    spec.edges[3].to = "V1.positive".into();
    spec.edges.remove(4);
    expect(&spec, "not_parallel", "/nodes/4/props/across/0");
}
