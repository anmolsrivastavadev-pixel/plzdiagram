use std::{env, fs};

use plzdiagram_core::{ExportFormat, Exporter, Geometry, ResolvedLayout};
use plzdiagram_domains::electrical::{layout::layout, svg::SvgExporter};

const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/electrical/series-loop.svg"
);

fn example() -> ResolvedLayout {
    let json = include_str!("../../../examples/electrical/series-loop.json");
    layout(&serde_json::from_str(json).unwrap()).unwrap()
}

fn svg(layout: &ResolvedLayout) -> String {
    let bytes = SvgExporter.export(layout, ExportFormat::Svg).unwrap();
    String::from_utf8(bytes).unwrap()
}

/// Regenerate with `UPDATE_GOLDEN=1 cargo test --locked`, then look at the SVG before committing.
#[test]
fn example_matches_golden_file() {
    let actual = svg(&example());
    if env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(GOLDEN, &actual).unwrap();
    }
    let expected = fs::read_to_string(GOLDEN).expect("golden file; run with UPDATE_GOLDEN=1");
    // A Windows checkout may turn line endings into CRLF.
    assert_eq!(actual, expected.replace("\r\n", "\n"));
    assert_eq!(
        actual,
        svg(&example()),
        "output must be byte-identical every time"
    );
}

#[test]
fn one_wire_per_edge_and_one_group_per_node_ending_on_pins() {
    let layout = example();
    let Geometry::Plane(scene) = &layout.geometry else {
        panic!("expected a 2d scene");
    };
    let svg = svg(&layout);
    assert_eq!(
        svg.matches(r#"<g class="part""#).count(),
        layout.spec.nodes.len()
    );
    for node in &layout.spec.nodes {
        assert!(svg.contains(&format!(r#"data-node="{}""#, node.id)));
    }
    // The wires come first; polylines after them belong to symbols.
    let wire_group = &svg[..svg.find("</g>").unwrap()];
    let wires: Vec<Vec<[f64; 2]>> = wire_group
        .split("<polyline points=\"")
        .skip(1)
        .map(|rest| {
            let pair = |p: &str| {
                p.split(',')
                    .map(|v| v.parse().unwrap())
                    .collect::<Vec<f64>>()
            };
            let points = &rest[..rest.find('"').unwrap()];
            points
                .split(' ')
                .map(|p| pair(p).try_into().unwrap())
                .collect()
        })
        .collect();
    assert_eq!(wires.len(), layout.spec.edges.len());
    let pin = |endpoint: &str| {
        let (id, port) = endpoint.split_once('.').unwrap();
        scene.nodes[id].ports[port]
    };
    for (edge, wire) in layout.spec.edges.iter().zip(&wires) {
        assert_eq!(wire.first(), Some(&pin(&edge.from)));
        assert_eq!(wire.last(), Some(&pin(&edge.to)));
    }
}

#[test]
fn unknown_types_get_a_plain_box_and_labels_are_escaped() {
    let mut layout = example();
    layout.spec.nodes[1].kind = "unknown".into();
    layout.spec.nodes[1].label = Some("<C1 & co>".into());
    let svg = svg(&layout);
    let group = &svg[svg.find(r#"data-type="unknown""#).unwrap()..];
    let group = &group[..group.find("</g>").unwrap()];
    assert!(group.contains("<rect "));
    assert!(group.contains("&lt;C1 &amp; co&gt;"));
}

#[test]
fn svg_only_adapter_rejects_other_formats() {
    let issue = SvgExporter
        .export(&example(), ExportFormat::Png)
        .unwrap_err();
    assert_eq!(issue.code, "unsupported_format");
    assert!(issue.hint.contains("ExportOptions"));
}

#[test]
fn xml_character_checks_cover_attributes_and_unicode_labels() {
    let mut layout = example();
    layout.spec.nodes[0].label = Some("Ω\t💡\n".into());
    assert!(svg(&layout).contains("Ω\t💡\n"));
    layout.spec.nodes[0].kind.push('\u{ffff}');
    let issue = SvgExporter.export(&layout, ExportFormat::Svg).unwrap_err();
    assert_eq!(issue.path, "/spec/nodes/0/type");
    assert_eq!(issue.code, "invalid_xml_character");
}

#[test]
fn values_use_engineering_units_and_respect_display_text() {
    let mut scene = example();
    for node in &mut scene.spec.nodes {
        node.label = None;
    }
    let text = svg(&scene);
    assert!(text.contains(">9 V</text>"));
    assert!(text.contains(">R1 470 Ω</text>"));
    assert!(text.contains(">D1 red</text>"));
    scene.spec.nodes[1].label = Some("R1 1 kΩ".into());
    assert!(svg(&scene).contains(">R1 1 kΩ</text>"));
    scene.spec.nodes[1].kind = "capacitor".into();
    scene.spec.nodes[1].label = None;
    scene.spec.nodes[1]
        .props
        .insert("capacitance_f".into(), serde_json::json!(1e-7));
    assert!(svg(&scene).contains(">R1 100 nF</text>"));
}

#[test]
fn accessible_text_follows_the_circuit_and_escapes_titles() {
    let mut scene = example();
    scene.spec.title = Some("A & B <loop>".into());
    let image = svg(&scene);
    assert!(image.contains("<title>A &amp; B &lt;loop&gt;</title>"));
    assert!(image.contains("resistor R1 470 Ω, then LED D1 Red"));
    assert!(image.find("<desc>").unwrap() < image.find("<rect ").unwrap());
    scene.spec.title = None;
    assert!(svg(&scene).contains("<title>Electrical circuit</title>"));
    scene.spec.title = Some("bad\u{1}".into());
    assert_eq!(
        SvgExporter
            .export(&scene, ExportFormat::Svg)
            .unwrap_err()
            .path,
        "/spec/title"
    );
}

#[test]
fn nested_description_distinguishes_series_and_parallel() {
    let spec = serde_json::from_str(include_str!(
        "../../../examples/electrical/nested-parallel.json"
    ))
    .unwrap();
    let image = svg(&layout(&spec).unwrap());
    assert_eq!(image.matches("2 parallel branches").count(), 2);
    assert!(image.contains("resistor R1 470 Ω, then LED D1 Red"));
}
