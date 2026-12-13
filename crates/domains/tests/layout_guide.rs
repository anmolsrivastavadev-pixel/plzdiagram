//! Keep the worked route and the illustrated examples in docs/layout.md reproducible.
use plzdiagram_core::Geometry;
use plzdiagram_domains::electrical::layout::layout;

#[test]
fn illustrated_layout_guide_matches_the_examples() {
    let guide = include_str!("../../../docs/layout.md");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    for link in guide.split("](").skip(1) {
        let target = link.split_once(')').unwrap().0;
        assert!(root.join(target).is_file(), "missing guide link {target}");
    }

    let route = guide
        .split_once("```json\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    let points: Vec<[f64; 2]> = serde_json::from_str(route).unwrap();
    let spec = serde_json::from_str(include_str!(
        "../../../examples/electrical/series-loop.json"
    ))
    .unwrap();
    let result = layout(&spec).unwrap();
    assert_eq!(result.spec.edges[0].from, "B1.positive");
    assert_eq!(result.spec.edges[0].to, "R1.a");
    let Geometry::Plane(scene) = result.geometry else {
        panic!("expected 2D layout")
    };
    assert_eq!(scene.routes[0], points);
}
