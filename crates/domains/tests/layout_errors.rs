use plzdiagram_core::{DiagramSpec, Geometry};
use plzdiagram_domains::{
    electrical::{layout::layout, svg::draw},
    render_svg,
    svg::Canvas,
};
use serde_json::json;

#[test]
fn missing_supply_and_dangling_pins_are_reported_together() {
    let spec = serde_json::from_value(json!({
        "domain": "electrical",
        "nodes": [{"id": "G", "type": "ground"}, {"id": "R3", "type": "resistor"}],
    }))
    .unwrap();
    let issues = render_svg(&spec).unwrap_err();
    assert_eq!(issues.len(), 4);
    let first = &issues[0];
    assert_eq!(first.code, "unsupported_topology");
    assert_eq!(first.path, "/nodes");
    assert!(first.hint.contains("battery"));
    for (issue, (path, pin)) in issues[1..].iter().zip([
        ("/nodes/0", "G.gnd"),
        ("/nodes/1", "R3.a"),
        ("/nodes/1", "R3.b"),
    ]) {
        assert_eq!(issue.path, path);
        assert!(issue.message.contains(pin));
        assert!(issue.hint.contains(pin));
    }
}

#[test]
fn malformed_imported_routes_are_rejected_before_svg_junction_sorting() {
    let spec: DiagramSpec =
        serde_json::from_str(include_str!("../../../examples/electrical/parallel.json")).unwrap();
    for bad in [
        vec![],
        vec![[0., 0.]],
        vec![[0., 0.], [f64::NAN, 1.]],
        vec![[f64::INFINITY, 0.], [0., 1.]],
    ] {
        let mut diagram = layout(&spec).unwrap();
        let Geometry::Plane(scene) = &mut diagram.geometry else {
            panic!("expected a plane")
        };
        scene.routes[2] = bad;
        let issue = draw(&diagram, &Canvas::default(), 0.).unwrap_err();
        assert_eq!(issue.code, "invalid_geometry");
        assert_eq!(issue.path, "/geometry/scene/routes/2");
        assert!(issue.message.contains("finite"));
        assert!(!issue.hint.is_empty());
    }
}
