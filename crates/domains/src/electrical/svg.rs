//! Draw a laid-out circuit as SVG with IEC textbook symbols. The text is built by
//! hand, and numbers are always formatted the same way, so output is byte-stable.

use std::fmt::Write;

use plzdiagram_core::{ExportFormat, Exporter, Geometry, Issue, Placement, ResolvedLayout};

use super::{CATALOG, LABEL_FONT as FONT, LABEL_GAP as GAP, label_width};
use crate::svg::{Canvas, num};

type Point = [f64; 2];

const STROKE: &str = r#"stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round""#;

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

/// Count distinct wire directions at each route vertex. A crossing with no
/// vertex on either wire is not a connection.
fn junctions(routes: &[Vec<Point>]) -> Vec<Point> {
    struct Vertex {
        at: Point,
        reach: Point,
        directions: u8,
    }

    // Record how far the wire continues right and down from each vertex.
    let mut vertices = Vec::new();
    for route in routes {
        for pair in route.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a == b || (a[0] != b[0] && a[1] != b[1]) {
                continue;
            }
            let (start, end) = if a < b { (a, b) } else { (b, a) };
            vertices.push(Vertex {
                at: start,
                reach: end,
                directions: 0,
            });
            vertices.push(Vertex {
                at: end,
                reach: end,
                directions: 0,
            });
        }
    }
    vertices.sort_unstable_by(|a, b| a.at.partial_cmp(&b.at).unwrap());
    vertices.dedup_by(|later, first| {
        if later.at != first.at {
            return false;
        }
        for axis in 0..2 {
            first.reach[axis] = first.reach[axis].max(later.reach[axis]);
        }
        true
    });

    // Sweep columns then rows. The furthest endpoint includes any rail
    // passing through a vertex, even if several routes trace that rail.
    for axis in [1, 0] {
        if axis == 0 {
            vertices.sort_by(|a, b| a.at[1].partial_cmp(&b.at[1]).unwrap());
        }
        for line in vertices.chunk_by_mut(|a, b| a.at[1 - axis] == b.at[1 - axis]) {
            let mut end = f64::NEG_INFINITY;
            for vertex in line {
                let pos = vertex.at[axis];
                vertex.directions += u8::from(end >= pos);
                end = end.max(vertex.reach[axis]);
                vertex.directions += u8::from(end > pos);
            }
        }
    }
    vertices
        .into_iter()
        .filter(|v| v.directions >= 3)
        .map(|v| v.at)
        .collect()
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
    let ink = canvas.ink();
    let stroke = format!(r#"fill="none" stroke="{ink}" {STROKE}"#);
    let mut bounds = Bounds(None);
    let mut body = format!("<g class=\"wires\" {stroke}>\n");
    for route in &scene.routes {
        route.iter().for_each(|&point| bounds.add(point));
        writeln!(body, r#"<polyline points="{}"/>"#, points(route)).unwrap();
    }
    body.push_str("</g>\n");

    const RADIUS: f64 = 2.5;
    for [x, y] in junctions(&scene.routes) {
        bounds.add([x - RADIUS, y - RADIUS]);
        bounds.add([x + RADIUS, y + RADIUS]);
        let [x, y] = [x, y].map(num);
        writeln!(
            body,
            r#"<circle cx="{x}" cy="{y}" r="{RADIUS}" fill="{ink}"/>"#
        )
        .unwrap();
    }

    for (id, placement) in &scene.nodes {
        let node = layout.spec.nodes.iter().find(|node| &node.id == id);
        if node.is_none() {
            check_xml(id, "/geometry/scene/nodes".into())?;
        }
        let kind = node.map_or("", |node| node.kind.as_str());
        let text = node
            .map(super::layout::part_label)
            .unwrap_or_else(|| id.clone());
        check_xml(&text, format!("/geometry/scene/nodes/{id}"))?;
        let [id, kind_attr] = [id.as_str(), kind].map(escape);
        writeln!(
            body,
            r#"<g class="part" data-node="{id}" data-type="{kind_attr}" {stroke}>"#
        )
        .unwrap();
        for shape in symbol(kind, node, placement, &mut bounds, ink) {
            writeln!(body, "{shape}").unwrap();
        }
        bounds.add(placement.min);
        bounds.add(placement.max);
        body.push_str(&label(placement, &text, &mut bounds, ink));
        body.push_str("</g>\n");
    }

    let title = layout
        .spec
        .title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Electrical circuit");
    check_xml(title, "/spec/title".into())?;
    let description = super::layout::description(&layout.spec);
    check_xml(&description, "/spec".into())?;
    let metadata = format!(
        "<title>{}</title>\n<desc>{}</desc>\n",
        escape(title),
        escape(&description)
    );
    canvas.frame(bounds.0.unwrap_or_default(), &metadata, body, margin)
}

/// Text above horizontal parts and right of upright ones. Its estimated size grows the view.
fn label(placement: &Placement<Point>, text: &str, bounds: &mut Bounds, ink: &str) -> String {
    let [[x0, y0], [x1, y1]] = [placement.min, placement.max];
    // Estimate the ink separately from the requested margin. Reserve a
    // full em for wide glyphs so they never consume the padding.
    let wide = text
        .chars()
        .filter(|c| !c.is_ascii() || "MWmw@%".contains(*c))
        .count();
    // Ubuntu Light also has capitals wider than the default two-thirds
    // em. A space saves at least the extra fifth of an em we allow each.
    let capitals = text.chars().filter(|c| "DHNOQU".contains(*c)).count();
    let extra = capitals.saturating_sub(text.matches(' ').count());
    let width = (2.0 * label_width(text) + wide as f64 * FONT) / 3.0 + extra as f64 * FONT / 5.0;
    let half_height = FONT / 2.0;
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
         font-family=\"sans-serif\" font-size=\"{FONT}\" fill=\"{ink}\" stroke=\"none\">{}</text>\n",
        escape(text)
    )
}

/// Shapes for one part, drawn along the line from its first catalog pin to its second.
fn symbol(
    kind: &str,
    node: Option<&plzdiagram_core::Node>,
    placement: &Placement<Point>,
    bounds: &mut Bounds,
    ink: &str,
) -> Vec<String> {
    let plain = || vec![rect(placement.min, placement.max)];
    let prop = |key: &str| node?.props.get(key)?.as_str();
    if kind == "ground"
        && let Some(&[x, y]) = placement.ports.get("gnd")
    {
        let line = |a: f64, b: f64, c: f64, d: f64| {
            format!(
                r#"<line x1="{}" y1="{}" x2="{}" y2="{}"/>"#,
                num(x + a),
                num(y + b),
                num(x + c),
                num(y + d)
            )
        };
        let mut shapes = vec![line(0., 0., 0., 16.), line(-9., 16., 9., 16.)];
        match prop("symbol") {
            Some("signal") => shapes.extend([line(-9., 16., 0., 26.), line(0., 26., 9., 16.)]),
            Some("chassis") => shapes.extend([-5., 2., 9.].map(|a| line(a, 16., a - 4., 23.))),
            _ => shapes.extend([line(-6., 20., 6., 20.), line(-3., 24., 3., 24.)]),
        }
        return shapes;
    }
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
    let circle = |t, r: f64| {
        let [x, y] = at(t, 0.).map(num);
        format!(r#"<circle cx="{x}" cy="{y}" r="{r}"/>"#)
    };
    match kind {
        "capacitor" => [
            leads(-3., 3.),
            [line(-3., -9., -3., 9.), line(3., -9., 3., 9.)],
        ]
        .concat(),
        "inductor" => {
            let mut shapes = leads(-12., 12.).to_vec();
            let [x, y] = at(-12., 0.).map(num);
            let mut path = format!("M{x} {y}");
            for t in [-6., 0., 6., 12.] {
                let [x, y] = at(t, 0.).map(num);
                write!(path, " A3 3 0 0 1 {x} {y}").unwrap();
            }
            shapes.push(format!(r#"<path d="{path}"/>"#));
            shapes
        }
        "switch" => {
            let mut shapes = leads(-10., 10.).to_vec();
            let blade = if prop("state") == Some("closed") {
                line(-6., 0., 6., 0.)
            } else {
                line(-6., -1., 7., -9.)
            };
            shapes.extend([circle(-8., 2.), circle(8., 2.), blade]);
            shapes
        }
        "lamp" => {
            let mut shapes = leads(-10., 10.).to_vec();
            shapes.extend([
                circle(0., 10.),
                line(-7., -7., 7., 7.),
                line(-7., 7., 7., -7.),
            ]);
            shapes
        }
        "ammeter" | "voltmeter" => {
            let mut shapes = leads(-10., 10.).to_vec();
            let [x, y] = center.map(num);
            let letter = if kind == "ammeter" { "A" } else { "V" };
            shapes.extend([circle(0.,10.),format!(r#"<text x="{x}" y="{y}" text-anchor="middle" dominant-baseline="middle" font-family="sans-serif" font-size="12" fill="{ink}" stroke="none">{letter}</text>"#)]);
            shapes
        }
        "diode" => [
            leads(-6., 6.),
            [
                shape("polygon", &[(-6., -6.), (6., 0.), (-6., 6.)]),
                line(6., -6., 6., 6.),
            ],
        ]
        .concat(),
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

#[cfg(test)]
mod tests {
    use super::junctions;

    #[test]
    fn branches_on_an_overlapping_rail_get_one_dot_each() {
        let routes = [
            vec![[0., 0.], [10., 0.], [10., 5.]],
            vec![[20., 5.], [20., 0.], [0., 0.]],
            vec![[30., 0.], [0., 0.]],
            vec![[10., 0.], [10., 5.]],
        ];
        assert_eq!(junctions(&routes), [[10., 0.], [20., 0.]]);
    }

    #[test]
    fn four_way_connection_requires_a_vertex() {
        let horizontal = vec![[-5., 0.], [5., 0.]];
        let mut vertical = vec![[0., 5.], [0., -5.]];
        assert!(junctions(&[horizontal.clone(), vertical.clone()]).is_empty());
        vertical.insert(1, [0., 0.]);
        assert_eq!(junctions(&[horizontal, vertical]), [[0., 0.]]);
    }
}
