use std::collections::BTreeSet;

use plzdiagram_core::{DiagramSpec, Issue};
use plzdiagram_domains::{
    electrical::catalog::{Argument, CATALOG},
    validate,
};
use serde_json::{Value, json};

fn check(nodes: Value, wires: &[(&str, &str)]) -> Vec<Issue> {
    let edges = wires
        .iter()
        .map(|(a, b)| json!({"from":a,"to":b}))
        .collect::<Vec<_>>();
    let spec =
        serde_json::from_value(json!({"domain":"electrical","nodes":nodes,"edges":edges})).unwrap();
    validate(&spec)
}

fn assert_issues(issues: Vec<Issue>, expected: &[(&str, &str)]) {
    let fields = issues
        .iter()
        .map(|i| (i.code, i.path.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(fields, expected, "{issues:?}");
    assert!(issues.iter().all(|i| !i.message.is_empty()));
}

#[test]
fn catalog_has_unique_kinds_ports_and_properties_and_consistent_meter_roles() {
    let mut kinds = BTreeSet::new();
    for part in CATALOG {
        assert!(part.kinds.iter().all(|kind| kinds.insert(kind)));
        let ports = part.ports().collect::<BTreeSet<_>>();
        assert_eq!(ports.len(), part.ports().count());
        let mut props = BTreeSet::new();
        assert!(part.props.iter().all(|(name, _)| props.insert(name)));
        assert_eq!(
            part.sense.is_some(),
            part.props
                .iter()
                .any(|(_, arg)| matches!(arg, Argument::Across))
        );
        if let Some(pair) = part.series {
            assert!(part.sections.contains(&pair.as_slice()));
        }
        if let Some(pair) = part.sense {
            assert!(
                pair.iter()
                    .all(|p| part.sections.contains(&[*p].as_slice()))
            );
        }
    }
}

#[test]
fn examples_are_valid_in_either_wire_direction() {
    for input in [
        include_str!("../../../examples/electrical/meters.json"),
        include_str!("../../../examples/electrical/parallel.json"),
        include_str!("../../../examples/electrical/led.json"),
    ] {
        let mut spec: DiagramSpec = serde_json::from_str(input).unwrap();
        assert_issues(validate(&spec), &[]);
        spec.nodes.reverse();
        spec.edges.reverse();
        for edge in &mut spec.edges {
            std::mem::swap(&mut edge.from, &mut edge.to);
        }
        assert_issues(validate(&spec), &[]);
    }
}

#[test]
fn diagnostics_cover_bad_ids_components_pins_and_escaped_properties() {
    let issues = check(
        json!([
            {"id":"bad.id","type":"mystery"},
            {"id":"R","type":"resistor","props":{"v~/":1,"resistance_ohm":"10"}},
            {"id":"U","type":"ic","props":{"pins":["VCC","OUT"]}}
        ]),
        &[("R", "U.OUT"), ("U.VCC", "R.a.b"), ("U.wrong", "R.zz")],
    );
    assert!(issues[6].message.contains("VCC, OUT"));
    assert_issues(
        issues,
        &[
            ("invalid_id", "/nodes/0/id"),
            ("unknown_component", "/nodes/0/type"),
            ("unknown_property", "/nodes/1/props/v~0~1"),
            ("invalid_property", "/nodes/1/props/resistance_ohm"),
            ("invalid_endpoint", "/edges/0/from"),
            ("invalid_endpoint", "/edges/1/to"),
            ("unknown_port", "/edges/2/from"),
            ("unknown_port", "/edges/2/to"),
        ],
    );
}

#[test]
fn wires_and_references_are_checked_once() {
    let nodes =
        json!([{"id":"U","type":"ic","props":{"pins":["a","b"]}},{"id":"G","type":"ground"}]);
    assert_issues(
        check(
            nodes,
            &[
                ("U.a", "G.gnd"),
                ("G.gnd", "U.a"),
                ("U.b", "U.b"),
                ("U.b", "X.pin"),
            ],
        ),
        &[
            ("unknown_node", "/edges/3/to"),
            ("duplicate_wire", "/edges/1"),
            ("self_wire", "/edges/2/to"),
        ],
    );
}

#[test]
fn measurement_needs_the_declared_contiguous_path() {
    let mut spec: DiagramSpec =
        serde_json::from_str(include_str!("../../../examples/electrical/meters.json")).unwrap();
    for (across, code, path) in [
        (json!(["R1"]), "not_parallel", "/nodes/4/props/across"),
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
            json!(["R1", "missing"]),
            "invalid_measurement_target",
            "/nodes/4/props/across/1",
        ),
        (
            json!(["V1"]),
            "invalid_measurement_target",
            "/nodes/4/props/across/0",
        ),
        (
            json!(["R1", "R1"]),
            "invalid_property",
            "/nodes/4/props/across/1",
        ),
    ] {
        spec.nodes[4].props.insert("across".into(), across);
        assert_issues(validate(&spec), &[(code, path)]);
    }
}

#[test]
fn voltage_probes_cannot_be_open_shorted_or_inserted_in_series() {
    let nodes = json!([
        {"id":"V","type":"voltmeter","props":{"across":["R"]}},
        {"id":"R","type":"resistor"},{"id":"B","type":"battery"}
    ]);
    assert_issues(
        check(nodes.clone(), &[("V.pos", "R.a")]),
        &[("unconnected_meter", "/nodes/0")],
    );
    assert_issues(
        check(
            nodes.clone(),
            &[("V.pos", "R.a"), ("V.neg", "B.pos"), ("B.pos", "R.a")],
        ),
        &[("shorted_meter", "/nodes/0")],
    );
    assert_issues(
        check(
            nodes,
            &[("V.pos", "R.a"), ("V.neg", "B.pos"), ("B.neg", "R.b")],
        ),
        &[("not_parallel", "/nodes/0/props/across")],
    );
}

#[test]
fn measurements_respect_isolated_windings_and_ignore_switch_state() {
    let nodes = json!([
        {"id":"V","type":"oscilloscope","props":{"across":["T","S"]}},
        {"id":"T","type":"transformer"},{"id":"S","type":"switch","props":{"state":"open"}}
    ]);
    assert_issues(
        check(
            nodes.clone(),
            &[("V.pos", "T.p1"), ("T.p2", "S.a"), ("S.b", "V.neg")],
        ),
        &[],
    );
    assert_issues(
        check(
            nodes,
            &[("V.pos", "T.p1"), ("T.s2", "S.a"), ("S.b", "V.neg")],
        ),
        &[("not_parallel", "/nodes/0/props/across/0")],
    );
}

#[test]
fn current_meter_rejects_shunts_and_two_branched_ends() {
    let nodes = json!([
        {"id":"A","type":"ammeter"},{"id":"R","type":"resistor"},
        {"id":"L","type":"lamp"},{"id":"B","type":"battery"},{"id":"T","type":"terminal"}
    ]);
    assert_issues(
        check(nodes.clone(), &[("A.pos", "R.a"), ("A.neg", "R.b")]),
        &[("not_in_series", "/nodes/0")],
    );
    assert_issues(
        check(
            nodes,
            &[
                ("A.pos", "R.a"),
                ("A.pos", "B.pos"),
                ("A.neg", "L.a"),
                ("A.neg", "T.pin"),
            ],
        ),
        &[("not_in_series", "/nodes/0")],
    );
}

#[test]
fn wattmeter_checks_both_coils() {
    let nodes = json!([
        {"id":"W","type":"wattmeter","props":{"across":["L"]}},
        {"id":"L","type":"lamp"},{"id":"B","type":"battery"}
    ]);
    let mut wires = [
        ("B.pos", "W.i_pos"),
        ("W.i_neg", "L.a"),
        ("B.neg", "L.b"),
        ("W.v_pos", "L.a"),
        ("W.v_neg", "L.b"),
    ];
    assert_issues(check(nodes.clone(), &wires), &[]);
    wires[0].0 = "L.b";
    wires[3].1 = "B.pos";
    assert_issues(
        check(nodes, &wires),
        &[
            ("not_parallel", "/nodes/0/props/across/0"),
            ("not_in_series", "/nodes/0"),
        ],
    );
}

#[test]
fn a_sensing_input_is_never_a_measured_branch() {
    let nodes = json!([
        {"id":"V","type":"voltmeter","props":{"across":["M"]}},
        {"id":"M","type":"voltmeter","props":{"across":["R"]}},
        {"id":"R","type":"resistor"}
    ]);
    assert_issues(
        check(
            nodes,
            &[
                ("V.pos", "M.pos"),
                ("V.neg", "M.neg"),
                ("M.pos", "R.a"),
                ("M.neg", "R.b"),
            ],
        ),
        &[("not_parallel", "/nodes/0/props/across/0")],
    );
}

#[test]
fn a_path_cannot_continue_past_the_negative_probe_and_loop_back() {
    let nodes = json!([
        {"id":"V","type":"voltmeter","props":{"across":["R","L","C"]}},
        {"id":"R","type":"resistor"},{"id":"L","type":"inductor"},{"id":"C","type":"capacitor"}
    ]);
    assert_issues(
        check(
            nodes,
            &[
                ("V.pos", "R.a"),
                ("V.neg", "R.b"),
                ("R.b", "L.a"),
                ("L.b", "C.a"),
                ("C.b", "V.neg"),
            ],
        ),
        &[("not_parallel", "/nodes/0/props/across/0")],
    );
}
