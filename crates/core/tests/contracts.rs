use plzdiagram_core::{DiagramSpec, ResolvedLayout, validate};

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
