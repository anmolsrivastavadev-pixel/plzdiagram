use plzdiagram_core::{DiagramSpec, ExportFormat, Exporter};
use plzdiagram_domains::electrical::{layout::layout, svg::SvgExporter};
use serde_json::json;
use std::{fs, path::Path};

fn render(kind: &str, props: serde_json::Value) -> String {
    let (a, b) = match kind {
        "diode" => ("anode", "cathode"),
        "ammeter" | "voltmeter" => ("positive", "negative"),
        _ => ("a", "b"),
    };
    let input = format!("G.{a}");
    let output = format!("G.{b}");
    let wires = match kind {
        "ground" => vec![
            ("G.gnd", "B.negative"),
            ("B.positive", "R.a"),
            ("R.b", "B.negative"),
        ],
        "voltmeter" => vec![
            ("B.positive", "R.a"),
            ("R.b", "B.negative"),
            ("G.positive", "R.a"),
            ("G.negative", "R.b"),
        ],
        _ => vec![
            ("B.positive", "R.a"),
            ("R.b", &input),
            (&output, "B.negative"),
        ],
    };
    let edges: Vec<_> = wires
        .iter()
        .map(|(from, to)| json!({"from":from, "to":to}))
        .collect();
    let spec: DiagramSpec = serde_json::from_value(json!({
        "domain":"electrical",
        "nodes":[
            {"id":"B","type":"battery"},
            {"id":"R","type":"resistor"},
            {"id":"G","type":kind,"props":props}
        ],
        "edges":edges
    }))
    .unwrap();
    let scene = layout(&spec).unwrap();
    String::from_utf8(SvgExporter.export(&scene, ExportFormat::Svg).unwrap()).unwrap()
}

#[test]
fn symbol_goldens() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical/symbols");
    for kind in [
        "capacitor",
        "inductor",
        "switch",
        "lamp",
        "diode",
        "ground",
        "ammeter",
        "voltmeter",
    ] {
        let props = if kind == "voltmeter" {
            json!({"across":["R"]})
        } else {
            json!({})
        };
        let svg = render(kind, props);
        let path = root.join(format!("{kind}.svg"));
        if std::env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
            fs::create_dir_all(&root).unwrap();
            fs::write(&path, &svg).unwrap();
        }
        assert_eq!(
            svg,
            fs::read_to_string(path).unwrap().replace("\r\n", "\n"),
            "{kind}"
        );
    }
}

#[test]
fn states_change_the_symbol() {
    assert_ne!(
        render("switch", json!({"state":"open"})),
        render("switch", json!({"state":"closed"}))
    );
    assert_ne!(
        render("ground", json!({"symbol":"signal"})),
        render("ground", json!({"symbol":"chassis"}))
    );
}
