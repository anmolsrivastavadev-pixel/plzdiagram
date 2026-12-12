use plzdiagram_domains::{electrical::CATALOG, validate};

#[test]
fn catalog_uses_main_pin_names_and_one_port_diagnostic() {
    let spec =
        serde_json::from_str(include_str!("../../../examples/electrical/meters.json")).unwrap();
    assert!(validate(&spec).is_empty());
    for kind in ["battery", "ammeter", "voltmeter"] {
        assert_eq!(
            CATALOG.iter().find(|p| p.kind == kind).unwrap().ports,
            ["positive", "negative"]
        );
    }
    let mut bad = spec;
    bad.edges[0].from = "B1.pos".into();
    let issues = validate(&bad);
    assert_eq!(issues.len(), 1);
    let issue = &issues[0];
    assert_eq!(
        (issue.code, issue.path.as_str()),
        ("unknown_port", "/edges/0/from")
    );
    assert!(issue.message.contains("pos"));
    assert!(issue.hint.contains("B1.positive"));
}

#[test]
fn property_diagnostics_have_escaped_paths_and_separate_repairs() {
    let spec = serde_json::from_str(
        r#"{"domain":"electrical","nodes":[
        {"id":"R","type":"resistor","props":{"bad~/key":1,"resistance_ohm":-1}},
        {"id":"V","type":"voltmeter","props":{"across":["R","R"]}}
    ]}"#,
    )
    .unwrap();
    let issues = validate(&spec);
    assert_eq!(
        issues.iter().map(|i| i.path.as_str()).collect::<Vec<_>>(),
        [
            "/nodes/0/props/bad~0~1key",
            "/nodes/0/props/resistance_ohm",
            "/nodes/1/props/across/1"
        ]
    );
    assert!(issues[0].hint.contains("resistance_ohm"));
    assert!(
        issues
            .iter()
            .all(|i| !i.message.is_empty() && !i.hint.is_empty() && !i.message.contains(&i.hint))
    );
}
