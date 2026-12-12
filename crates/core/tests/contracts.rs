use plzdiagram_core::{Component, DiagramSpec, ResolvedLayout, validate, validate_with_catalog};

#[test]
fn example_is_valid() {
    let spec = serde_json::from_str(include_str!("../../../examples/hello.json")).unwrap();
    assert!(validate(&spec).is_empty());
}

#[test]
fn errors_follow_input_order_and_reference_the_offending_field() {
    let spec: DiagramSpec =
        serde_json::from_str(include_str!("../../../tests/contracts/issues.json")).unwrap();
    let issues = validate(&spec);
    assert!(issues[0].message.contains("/nodes/0/id"));
    assert!(issues[0].hint.contains("unique ID"));
    assert!(issues[1].hint.contains("existing node ID (a)"));
    let actual: Vec<_> = issues.iter().map(|i| (i.code, i.path.as_str())).collect();
    assert_eq!(
        actual,
        [
            ("duplicate_id", "/nodes/1/id"),
            ("unknown_node", "/edges/0/to"),
            ("unknown_node", "/edges/1/from"),
        ]
    );
}

#[test]
fn missing_nodes_with_an_empty_diagram_have_a_possible_repair() {
    let spec = serde_json::from_str(
        r#"{"domain":"example","nodes":[],"edges":[{"from":"q.pin","to":"r"}]}"#,
    )
    .unwrap();
    let issues = validate(&spec);
    assert_eq!(issues.len(), 2);
    assert!(issues.iter().all(|i| i.code == "unknown_node"));
    assert!(issues.iter().all(|i| i.hint.contains("Add a node")));
}

#[test]
fn dimensions_are_consistent() {
    for json in [
        include_str!("../../../tests/contracts/plane.json"),
        include_str!("../../../tests/contracts/space.json"),
    ] {
        let layout: ResolvedLayout = serde_json::from_str(json).unwrap();
        let canonical = serde_json::to_string(&layout).unwrap();
        let restored: ResolvedLayout = serde_json::from_str(&canonical).unwrap();
        assert_eq!(canonical, serde_json::to_string(&restored).unwrap());
    }
    assert!(
        serde_json::from_str::<ResolvedLayout>(include_str!(
            "../../../tests/contracts/invalid.json"
        ))
        .is_err()
    );
}

#[test]
fn a_catalog_checks_both_ends_and_preserves_endpoint_order() {
    let spec = serde_json::from_str(
        r#"{
        "domain":"example",
        "nodes":[{"id":"n","type":"box"}],
        "edges":[{"from":"n.out","to":"n."},{"from":"n.in","to":"n.in"}]
    }"#,
    )
    .unwrap();
    let catalog = [Component {
        kind: "box".into(),
        ports: vec!["in".into()],
    }];
    let issues = validate_with_catalog(&spec, Some(&catalog));
    assert_eq!(issues.len(), 2);
    assert_eq!(issues[0].path, "/edges/0/from");
    assert_eq!(issues[1].path, "/edges/0/to");
    assert!(
        issues
            .iter()
            .all(|i| i.code == "unknown_port" && i.hint.contains("n.in"))
    );

    let generic = validate(&spec);
    assert_eq!(generic.len(), 1);
    assert_eq!(generic[0].path, "/edges/0/to");
    assert!(generic[0].hint.contains("trailing dot"));
}
