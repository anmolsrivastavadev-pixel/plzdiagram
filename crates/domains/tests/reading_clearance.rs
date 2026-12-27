//! Values drawn beside parts must not run into their neighbours.
use plzdiagram_core::Geometry;
use plzdiagram_domains::{
    electrical::{
        layout::layout,
        svg::{DrawingOptions, draw_with_options},
    },
    svg::Canvas,
};

/// Each reading line as [left, top, right, bottom], measured with DejaVu Sans
/// advances: the desktop preview's font, wider than the export one.
fn reading_boxes(svg: &str) -> Vec<(String, [f64; 4])> {
    svg.split(r#"<text class="measurement""#)
        .skip(1)
        .map(|element| {
            let (attributes, rest) = element.split_once('>').unwrap();
            let line = rest.split('<').next().unwrap();
            let value = |name: &str| {
                let (_, after) = attributes.split_once(&format!(" {name}=\""))?;
                after.split('"').next()
            };
            let number = |name: &str| value(name).map(|v| v.parse::<f64>().unwrap());
            let [x, y, font] = ["x", "y", "font-size"].map(|name| number(name).unwrap());
            let ems: f64 = line
                .chars()
                .map(|c| match c {
                    ' ' | '.' | '·' => 0.32,
                    'i' | 'l' => 0.278,
                    'm' => 0.974,
                    'M' => 0.863,
                    'V' | 'A' => 0.684,
                    'Ω' => 0.764,
                    _ => 0.636,
                })
                .sum();
            let width = number("textLength").unwrap_or(ems * font);
            let left = match value("text-anchor") {
                Some("middle") => x - width / 2.0,
                _ => x,
            };
            let area = [left, y - font / 2.0, left + width, y + font / 2.0];
            (line.to_owned(), area)
        })
        .collect()
}

/// Draw with values on, and check no reading touches a part or another reading.
fn clear_readings(json: &str, large_text: bool) -> Vec<String> {
    let resolved = layout(&serde_json::from_str(json).unwrap()).unwrap();
    let options = DrawingOptions {
        show_measurements: true,
        large_text,
        ..Default::default()
    };
    let svg = draw_with_options(&resolved, &Canvas::default(), 0., options).unwrap();
    let Geometry::Plane(scene) = &resolved.geometry else {
        panic!("expected a 2d scene");
    };
    let readings = reading_boxes(&svg);
    let apart = |a: [f64; 4], b: [f64; 4]| a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1];
    for (i, (line, area)) in readings.iter().enumerate() {
        for (id, part) in &scene.nodes {
            let [[mut x0, mut y0], [mut x1, mut y1]] = [part.min, part.max];
            // A resistor's body is half as thick as the box it is placed in.
            if resolved
                .spec
                .nodes
                .iter()
                .any(|n| n.id == *id && n.kind == "resistor")
            {
                if x1 - x0 < y1 - y0 {
                    (x0, x1) = (x0 + 5.0, x1 - 5.0);
                } else {
                    (y0, y1) = (y0 + 5.0, y1 - 5.0);
                }
            }
            assert!(apart(*area, [x0, y0, x1, y1]), "'{line}' touches {id}");
        }
        for (other, taken) in &readings[i + 1..] {
            assert!(apart(*area, *taken), "'{line}' touches '{other}'");
        }
    }
    readings.into_iter().map(|(line, _)| line).collect()
}

#[test]
fn a_reading_splits_only_when_it_would_reach_the_next_rung() {
    let divider = include_str!("../../../examples/electrical/voltage-divider.json")
        .replace(r#""voltage_v": 6"#, r#""voltage_v": 9"#)
        .replace(r#""reading_v": 3"#, r#""reading_v": 4.5"#);
    // R2 sits beside the voltmeter. The battery and R1 have room.
    assert_eq!(
        clear_readings(&divider, true),
        ["9 V · 4.5 mA", "4.5 V · 4.5 mA", "4.5 V", "4.5 mA"]
    );
    assert_eq!(
        clear_readings(&divider, false),
        ["9 V · 4.5 mA", "4.5 V · 4.5 mA", "4.5 V · 4.5 mA"]
    );
}

#[test]
fn long_readings_stay_clear_of_their_neighbours() {
    // Short labels leave the narrowest pitch beside long values.
    let resistor = |id: &str| {
        format!(
            r#"{{"id": "{id}", "type": "resistor", "label": "{id}", "props": {{"resistance_ohm": 2020}}}}"#
        )
    };
    let circuit = |edges: &str| {
        format!(
            r#"{{"domain": "electrical", "nodes": [{{"id": "B1", "type": "battery", "props": {{"voltage_v": 2.46912}}}}, {}, {}], "edges": [{edges}]}}"#,
            resistor("R1"),
            resistor("R2")
        )
    };
    let series = circuit(
        r#"{"from": "B1.positive", "to": "R1.a"}, {"from": "R1.b", "to": "R2.a"}, {"from": "R2.b", "to": "B1.negative"}"#,
    );
    let parallel = circuit(
        r#"{"from": "B1.positive", "to": "R1.a"}, {"from": "R1.b", "to": "B1.negative"}, {"from": "B1.positive", "to": "R2.a"}, {"from": "R2.b", "to": "B1.negative"}"#,
    );
    for large_text in [false, true] {
        clear_readings(&series, large_text);
        clear_readings(&parallel, large_text);
    }
}
