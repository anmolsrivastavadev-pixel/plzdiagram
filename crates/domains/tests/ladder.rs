use plzdiagram_core::DiagramSpec;
use plzdiagram_domains::electrical::layout::layout;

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

#[test]
fn parallel_branches_are_recognised_but_not_drawn_yet() {
    let spec = circuit(
        "B1:battery R1:resistor R2:resistor",
        "B1.positive-R1.a B1.positive-R2.a R1.b-B1.negative R2.b-B1.negative",
    );
    let issues = layout(&spec).unwrap_err();
    let paths: Vec<_> = issues.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(paths, ["/edges/1/from", "/edges/3/to"]);
    assert!(
        issues
            .iter()
            .all(|i| i.code == "unsupported_topology" && i.message.contains("not drawn yet"))
    );
}

#[test]
fn a_bridge_or_shorted_battery_is_rejected() {
    let bridge = circuit(
        "B1:battery R1:resistor R2:resistor R3:resistor R4:resistor R5:resistor",
        "B1.positive-R1.a B1.positive-R2.a R1.b-R3.a R2.b-R4.a R1.b-R5.a R5.b-R2.b \
         R3.b-B1.negative R4.b-B1.negative",
    );
    let shorted = circuit(
        "B1:battery R1:resistor",
        "B1.positive-R1.a R1.b-B1.negative B1.positive-B1.negative",
    );
    for (spec, path, named) in [
        (bridge, "/nodes/1", "R1, R2, R3, R4, R5"),
        (shorted, "/nodes/0", "B1"),
    ] {
        let issues = layout(&spec).unwrap_err();
        let issue = &issues[0];
        assert_eq!(
            (issue.code, issue.path.as_str()),
            ("unsupported_topology", path)
        );
        assert!(issue.message.contains(named), "{issue:#?}");
        assert!(issue.hint.contains("Only series loops are supported"));
    }
}
