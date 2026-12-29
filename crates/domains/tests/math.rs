use plzdiagram_core::{DiagramSpec, ExportFormat, Exporter, Geometry, ResolvedLayout, Scene};
use plzdiagram_domains::math::{layout::layout, svg};
use plzdiagram_domains::svg::{Canvas, DrawingOptions};
use plzdiagram_domains::{render_svg, validate};
use serde_json::{Value, json};
use std::{env, fs, path::Path};

const EXAMPLE: &str = include_str!("../../../examples/math/triangle.json");

fn spec(value: Value) -> DiagramSpec {
    serde_json::from_value(value).unwrap()
}

/// Unlabelled points named p0, p1 and so on, joined in order.
fn path(points: &[[f64; 2]]) -> DiagramSpec {
    let node = |(i, [x, y]): (usize, &[f64; 2])| json!({"id": format!("p{i}"), "type": "point", "props": {"x": x, "y": y}});
    let edge = |i: usize| json!({"from": format!("p{}", i - 1), "to": format!("p{i}")});
    spec(json!({
        "domain": "math",
        "nodes": points.iter().enumerate().map(node).collect::<Vec<_>>(),
        "edges": (1..points.len()).map(edge).collect::<Vec<_>>()
    }))
}

fn scene(layout: &ResolvedLayout) -> &Scene<[f64; 2]> {
    let Geometry::Plane(scene) = &layout.geometry else {
        panic!("math should be planar")
    };
    scene
}

fn draw(spec: &DiagramSpec) -> String {
    String::from_utf8(render_svg(spec).unwrap_or_else(|issues| panic!("{issues:#?}"))).unwrap()
}

fn attribute<'a>(tag: &'a str, name: &str) -> &'a str {
    let start = tag.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
    tag[start..].split('"').next().unwrap()
}

/// Text and its reserved area, for drawings with one-line ASCII labels.
fn texts(svg: &str) -> Vec<(String, [f64; 4])> {
    svg.lines()
        .filter(|line| line.starts_with("<text"))
        .map(|line| {
            let number = |name| attribute(line, name).parse::<f64>().unwrap();
            let text = line.split_once('>').unwrap().1.split('<').next().unwrap();
            let font = number("font-size");
            let width = text.len() as f64 * font * 0.6;
            let left = match attribute(line, "text-anchor") {
                "start" => number("x"),
                "end" => number("x") - width,
                _ => number("x") - width / 2.0,
            };
            let area = [left, number("y") - font * 0.75, left + width, number("y")];
            (text.to_owned(), area)
        })
        .collect()
}

#[test]
fn example_places_points_at_their_coordinates() {
    let spec = spec(serde_json::from_str(EXAMPLE).unwrap());
    assert!(validate(&spec).is_empty());
    let resolved = layout(&spec).unwrap();
    resolved.check_geometry().unwrap();
    // One unit is one 40-unit tick, and y points down in the scene.
    for (id, position) in [
        ("A", [-80., 120.]),
        ("B", [160., 120.]),
        ("C", [160., -200.]),
    ] {
        let placement = &scene(&resolved).nodes[id];
        assert_eq!([placement.min, placement.max], [position; 2], "{id}");
    }
    assert_eq!(scene(&resolved).routes[2], [[-80., 120.], [160., -200.]]);

    let svg = draw(&spec);
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/math/triangle.svg");
    if env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(&golden, &svg).unwrap();
    }
    let expected = fs::read_to_string(golden).unwrap().replace("\r\n", "\n");
    assert_eq!(svg, expected);
    assert_eq!(svg, draw(&spec));
    let direct = svg::SvgExporter.export(&resolved, ExportFormat::Svg);
    assert_eq!(direct.unwrap(), svg.as_bytes());
    for text in ["A(-2, -3)", "B(4, -3)", "C(4, 5)", "6", "8", "10", "x", "y"] {
        assert!(texts(&svg).iter().any(|(t, _)| t == text), "missing {text}");
    }
}

#[test]
fn issues_name_the_code_location_and_repair() {
    let issues = validate(&spec(json!({
        "domain": "math",
        "nodes": [
            {"id": "a b", "type": "point", "props": {"x": 1, "y": 1}},
            {"id": "B", "type": "piont"},
            {"id": "C", "type": "point", "props": {"X/": 1, "y": "2"}},
            {"id": "D", "type": "point", "props": {"x": 0, "y": 1e10}},
            {"id": "E", "type": "point", "props": {"x": 0, "y": 0}},
            {"id": "F", "type": "point", "props": {"x": 0.0, "y": -0.0}},
            {"id": "G", "type": "circle"}
        ],
        "edges": [
            {"from": "E", "to": "missing"},
            {"from": "E.x", "to": "F"},
            {"from": "E", "to": "F"},
            {"from": "D", "to": "D"},
            {"from": "C", "to": "D"}
        ]
    })));
    let found: Vec<_> = issues.iter().map(|i| (i.code, i.path.as_str())).collect();
    assert_eq!(
        found,
        [
            ("unknown_node", "/edges/0/to"),
            ("unknown_port", "/edges/1/from"),
            ("invalid_id", "/nodes/0/id"),
            ("unknown_component", "/nodes/1/type"),
            ("unknown_property", "/nodes/2/props/X~1"),
            ("missing_property", "/nodes/2/props/x"),
            ("invalid_property", "/nodes/2/props/y"),
            ("invalid_property", "/nodes/3/props/y"),
            ("unknown_component", "/nodes/6/type"),
            ("degenerate_segment", "/edges/2/to"),
            ("degenerate_segment", "/edges/3/to"),
        ]
    );
    assert!(issues[3].hint.contains("Did you mean 'point'?"));
    assert!(issues[6].hint.contains("unquoted number"));
    assert!(issues.iter().all(|issue| !issue.hint.is_empty()));
}

#[test]
fn labels_and_ticks_stay_apart_and_inside_the_drawing() {
    let star: Vec<_> = (0..12)
        .flat_map(|i| {
            let angle = f64::from(i) * std::f64::consts::FRAC_PI_6;
            [[0.0, 0.0], [4.0 * angle.cos(), 4.0 * angle.sin()]]
        })
        .skip(1)
        .step_by(2)
        .collect();
    for (name, points) in [
        ("empty", vec![]),
        ("origin", vec![[0.0, 0.0]]),
        (
            "first quadrant",
            vec![[0.0, 0.0], [30.0, 0.0], [25.0, 20.0]],
        ),
        ("flat", vec![[-3.0, 0.0], [4.0, 0.0]]),
        ("polygon", star),
        ("same place", vec![[1.0, 1.0], [2.0, 2.0], [1.0, 1.0]]),
        ("far", vec![[1000.0, 2000.5], [1000.8, 2001.2]]),
        ("far left", vec![[-1000.0, -1.0], [-1004.0, -2.0]]),
        ("large", vec![[-1e9, -1e9], [1e9, 1e9]]),
        ("small", vec![[0.0, 0.0], [3e-6, 2e-6]]),
    ] {
        let resolved = layout(&path(&points)).unwrap();
        for large_text in [false, true] {
            let options = DrawingOptions {
                large_text,
                ..Default::default()
            };
            let svg = svg::draw_with_options(&resolved, &Canvas::default(), 0.0, options).unwrap();
            let texts = texts(&svg);
            assert!(texts.len() > points.len() + 2, "{name} has no tick values");
            let view: Vec<f64> = attribute(&svg, "viewBox")
                .split(' ')
                .map(|n| n.parse().unwrap())
                .collect();
            for (i, (text, a)) in texts.iter().enumerate() {
                assert!(
                    a[0] >= view[0]
                        && a[1] >= view[1]
                        && a[2] <= view[0] + view[2]
                        && a[3] <= view[1] + view[3],
                    "{name}: '{text}' is clipped"
                );
                for (other, b) in &texts[..i] {
                    let apart = a[0] >= b[2] || b[0] >= a[2] || a[1] >= b[3] || b[1] >= a[3];
                    assert!(apart, "{name}: '{text}' overlaps '{other}'");
                }
            }
        }
    }
}

#[test]
fn ticks_use_round_steps_and_show_zero_only_when_it_is_near() {
    let values = |points: &[[f64; 2]]| {
        let texts = texts(&draw(&path(points)));
        let ticks = texts.into_iter().map(|(text, _)| text);
        ticks
            .filter(|t| t.parse::<f64>().is_ok())
            .collect::<Vec<_>>()
    };
    let near = values(&[[0.1, 0.1], [0.3, 0.2]]);
    assert!(near.contains(&"0".into()) && near.contains(&"0.3".into()));
    assert!(!near.contains(&"0.35".into()));
    let far = values(&[[1000.0, 5000.0], [1010.0, 5005.0]]);
    assert!(far.contains(&"1000".into()) && far.contains(&"5000".into()));
    assert!(!far.contains(&"0".into()));
}

#[test]
fn drawing_rejects_layouts_that_contradict_the_coordinates() {
    let example = || layout(&spec(serde_json::from_str(EXAMPLE).unwrap())).unwrap();
    let error = |layout: &ResolvedLayout| {
        let issue = svg::draw(layout, &Canvas::default(), 0.0).unwrap_err();
        (issue.code, issue.path)
    };
    let mut value = serde_json::to_value(example()).unwrap();
    value["geometry"]["scene"]["nodes"]["A"]["min"][0] = json!(-90);
    let moved = serde_json::from_value(value).unwrap();
    assert_eq!(
        error(&moved),
        ("invalid_geometry", "/geometry/scene/nodes/A".into())
    );
    let mut changed = example();
    changed.spec.nodes[1].props.remove("x");
    assert_eq!(
        error(&changed),
        ("missing_property", "/spec/nodes/1/props/x".into())
    );
    let space = include_str!("../../../tests/contracts/space.json");
    assert_eq!(
        error(&serde_json::from_str(space).unwrap()),
        ("unsupported_geometry", "/geometry/dimension".into())
    );
}

#[test]
fn labels_are_escaped_and_reject_control_characters() {
    let mut spec = path(&[[0.0, 0.0], [1.0, 1.0]]);
    spec.nodes[0].label = Some("a < b & c".into());
    assert!(draw(&spec).contains(">a &lt; b &amp; c</text>"));
    spec.edges[0].label = Some("bad\u{1}".into());
    let issue = &render_svg(&spec).unwrap_err()[0];
    assert_eq!(
        (issue.code, issue.path.as_str()),
        ("invalid_xml_character", "/edges/0/label")
    );
}

#[test]
fn direct_math_layout_rejects_another_domains_edges() {
    let chart = spec(json!({
        "domain": "flowchart",
        "nodes": [{"id":"a","type":"start"}, {"id":"b","type":"end"}],
        "edges": [{"from":"a","to":"b"}]
    }));
    let issues = layout(&chart).unwrap_err();
    assert_eq!(issues[0].code, "domain_mismatch");
    assert_eq!(issues[0].path, "/domain");
}
