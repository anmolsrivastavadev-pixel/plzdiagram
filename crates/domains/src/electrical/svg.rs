//! Draw a laid-out circuit as SVG with IEC textbook symbols. The text is built by
//! hand, and numbers are always formatted the same way, so output is byte-stable.

use std::fmt::Write;

use plzdiagram_core::{ExportFormat, Exporter, Geometry, Issue, Placement, ResolvedLayout};

use super::CATALOG;
use crate::svg::{Canvas, num};

type Point = [f64; 2];

const FONT: f64 = 10.0;
const GAP: f64 = 4.0;
const STROKE: &str = r#"fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round""#;

/// Exports electrical layouts. Use plzdiagram-export for other output formats.
pub struct SvgExporter;

impl Exporter for SvgExporter {
    type Error = Issue;

    fn export(&self, layout: &ResolvedLayout, format: ExportFormat) -> Result<Vec<u8>, Issue> {
        match format {
            ExportFormat::Svg => draw(layout, &Canvas::default(), 0.0).map(String::into_bytes),
            _ => Err(Issue {
                code: "unsupported_format",
                path: String::new(),
                message: "SvgExporter only produces SVG.".into(),
                hint: "Use plzdiagram_export::ExportOptions for PNG, PDF or layout JSON.".into(),
            }),
        }
    }
}

/// Smallest box around everything drawn, as [min x, min y, max x, max y].
struct Bounds(Option<[f64; 4]>);

impl Bounds {
    fn add(&mut self, [x, y]: Point) {
        let [x0, y0, x1, y1] = self.0.unwrap_or([x, y, x, y]);
        self.0 = Some([x0.min(x), y0.min(y), x1.max(x), y1.max(y)]);
    }
}

fn points(points: &[Point]) -> String {
    let pairs: Vec<_> = points
        .iter()
        .map(|&[x, y]| format!("{},{}", num(x), num(y)))
        .collect();
    pairs.join(" ")
}

fn check_xml(text: &str, path: String) -> Result<(), Issue> {
    if let Some(c) = text.chars().find(|&c| !matches!(c, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')) {
        return Err(Issue {
            code: "invalid_xml_character",
            path,
            message: format!("SVG cannot contain the character U+{:04X}.", c as u32),
            hint: "Remove this character or replace it with a space before exporting.".into(),
        });
    }
    Ok(())
}

fn escape(text: &str) -> String {
    let pairs = [
        ('&', "&amp;"),
        ('<', "&lt;"),
        ('>', "&gt;"),
        ('"', "&quot;"),
        ('\'', "&apos;"),
    ];
    text.chars()
        .map(|c| {
            pairs
                .iter()
                .find(|p| p.0 == c)
                .map_or(c.to_string(), |p| p.1.into())
        })
        .collect()
}

fn rect([x0, y0]: Point, [x1, y1]: Point) -> String {
    let [x, y, w, h] = [x0, y0, x1 - x0, y1 - y0].map(num);
    format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}"/>"#)
}

/// Draw the resolved scene, with optional additional page margins in CSS pixels.
pub fn draw(layout: &ResolvedLayout, canvas: &Canvas, margin: f64) -> Result<String, Issue> {
    layout.check_geometry()?;
    let Geometry::Plane(scene) = &layout.geometry else {
        return Err(Issue {
            code: "unsupported_geometry",
            path: "/geometry/dimension".into(),
            message: "Electrical SVG export draws 2d layouts only; this layout is 3d.".into(),
            hint: "Lay the circuit out with electrical::layout::layout, which returns 2d.".into(),
        });
    };
    for (i, node) in layout.spec.nodes.iter().enumerate() {
        for (field, value) in [
            ("id", node.id.as_str()),
            ("type", &node.kind),
            ("label", node.label.as_deref().unwrap_or_default()),
        ] {
            check_xml(value, format!("/spec/nodes/{i}/{field}"))?;
        }
    }
    if scene
        .nodes
        .values()
        .flat_map(|p| [&p.min, &p.max].into_iter().chain(p.ports.values()))
        .chain(scene.routes.iter().flatten())
        .flatten()
        .any(|v| v.abs() > 10_000_000.0)
    {
        return Err(Issue {
            code: "invalid_geometry",
            path: "/geometry/scene".into(),
            message: "Drawing coordinates exceed 10000000 units.".into(),
            hint: "Reduce the coordinate range or export resolved JSON.".into(),
        });
    }
    let mut bounds = Bounds(None);
    let mut body = format!("<g class=\"wires\" {STROKE}>\n");
    for route in &scene.routes {
        route.iter().for_each(|&point| bounds.add(point));
        writeln!(body, r#"<polyline points="{}"/>"#, points(route)).unwrap();
    }
    body.push_str("</g>\n");

    for (id, placement) in &scene.nodes {
        let node = layout.spec.nodes.iter().find(|node| &node.id == id);
        if node.is_none() {
            check_xml(id, "/geometry/scene/nodes".into())?;
        }
        let kind = node.map_or("", |node| node.kind.as_str());
        let text = node.and_then(|node| node.label.as_deref()).unwrap_or(id);
        let [id, kind_attr] = [id.as_str(), kind].map(escape);
        writeln!(
            body,
            r#"<g class="part" data-node="{id}" data-type="{kind_attr}" {STROKE}>"#
        )
        .unwrap();
        for shape in symbol(kind, placement, &mut bounds) {
            writeln!(body, "{shape}").unwrap();
        }
        bounds.add(placement.min);
        bounds.add(placement.max);
        body.push_str(&label(placement, text, &mut bounds, canvas.padding));
        body.push_str("</g>\n");
    }

    canvas.frame(bounds.0.unwrap_or_default(), body, margin)
}

/// Text above horizontal parts and right of upright ones. Its estimated size grows the view.
fn label(placement: &Placement<Point>, text: &str, bounds: &mut Bounds, padding: f64) -> String {
    let [[x0, y0], [x1, y1]] = [placement.min, placement.max];
    // Keep the original framing for short labels. Allow for wide glyphs and
    // descenders that extend beyond the nominal text box into the padding.
    let count = text.chars().count() as f64;
    let width = (count * FONT * 0.6).max(count * FONT * 1.1 + 2.0 - padding);
    let half_height = (FONT / 2.0).max(FONT - padding);
    let (anchor, [x, y], left) = if x1 - x0 >= y1 - y0 {
        let at = [(x0 + x1) / 2.0, y0 - GAP - FONT / 2.0];
        ("middle", at, at[0] - width / 2.0)
    } else {
        ("start", [x1 + GAP, (y0 + y1) / 2.0], x1 + GAP)
    };
    bounds.add([left, y - half_height]);
    bounds.add([left + width, y + half_height]);
    let [x, y] = [x, y].map(num);
    format!(
        "<text x=\"{x}\" y=\"{y}\" text-anchor=\"{anchor}\" dominant-baseline=\"middle\" \
         font-family=\"sans-serif\" font-size=\"{FONT}\" fill=\"black\" stroke=\"none\">{}</text>\n",
        escape(text)
    )
}

/// Shapes for one part, drawn along the line from its first catalog pin to its second.
fn symbol(kind: &str, placement: &Placement<Point>, bounds: &mut Bounds) -> Vec<String> {
    let plain = || vec![rect(placement.min, placement.max)];
    let part = CATALOG.iter().find(|part| part.kind == kind);
    let pins = part.and_then(|part| {
        let pin = |i: usize| placement.ports.get(part.ports.get(i)?).copied();
        Some([pin(0)?, pin(1)?])
    });
    let Some([a, b]) = pins else {
        return plain();
    };
    let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    if length == 0.0 {
        return plain();
    }
    let half = length / 2.0;
    let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
    // Across the part, away from the label: down for horizontal parts, left for upright.
    let n = if u[1] == 0.0 { [0.0, 1.0] } else { [-1.0, 0.0] };
    let center = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    // A point `t` along the part from its center and `s` across it.
    let bounds = std::cell::RefCell::new(bounds);
    let at = |t: f64, s: f64| {
        let point = [0, 1].map(|i| center[i] + u[i] * t + n[i] * s);
        bounds.borrow_mut().add(point);
        point
    };
    let line = |t0: f64, s0: f64, t1: f64, s1: f64| {
        let [[x1, y1], [x2, y2]] = [at(t0, s0), at(t1, s1)].map(|p| p.map(num));
        format!(r#"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"/>"#)
    };
    let shape = |tag: &str, corners: &[(f64, f64)]| {
        let corners: Vec<_> = corners.iter().map(|&(t, s)| at(t, s)).collect();
        format!(r#"<{tag} points="{}"/>"#, points(&corners))
    };
    // Leads from each pin to the symbol body, which spans `from..to` along the part.
    let leads = |from: f64, to: f64| [line(-half, 0.0, from, 0.0), line(to, 0.0, half, 0.0)];
    let arrow = |t: f64| {
        let (tip_t, tip_s) = (t + 3.5, 10.0);
        let head = [(tip_t - 2.5, tip_s), (tip_t, tip_s), (tip_t, tip_s - 2.5)];
        let thin = |shape: String| shape.replace("/>", r#" stroke-width="0.75"/>"#);
        [line(t, 6.5, tip_t, tip_s), shape("polyline", &head)].map(thin)
    };
    match kind {
        // Long plate at the positive pin, short thick plate at the negative pin.
        "battery" => [
            leads(-3.0, 3.0).to_vec(),
            vec![line(-3.0, -9.0, -3.0, 9.0)],
            vec![line(3.0, -5.0, 3.0, 5.0).replace("/>", r#" stroke-width="3"/>"#)],
        ]
        .concat(),
        "resistor" => [
            leads(-12.0, 12.0).to_vec(),
            vec![shape(
                "polygon",
                &[(-12.0, -5.0), (12.0, -5.0), (12.0, 5.0), (-12.0, 5.0)],
            )],
        ]
        .concat(),
        // Triangle from anode to cathode, bar at the cathode, light arrows pointing out.
        "led" => [
            leads(-6.0, 6.0).to_vec(),
            vec![shape("polygon", &[(-6.0, -6.0), (6.0, 0.0), (-6.0, 6.0)])],
            vec![line(6.0, -6.0, 6.0, 6.0)],
            arrow(-5.0).to_vec(),
            arrow(0.0).to_vec(),
        ]
        .concat(),
        _ => plain(),
    }
}
