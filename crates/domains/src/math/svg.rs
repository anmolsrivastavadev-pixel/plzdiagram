//! Draw a resolved coordinate plane as byte-stable SVG.

use std::fmt::Write;

use plzdiagram_core::{ExportFormat, Exporter, Geometry, Issue, ResolvedLayout, Scene};

use super::coordinates;
use super::layout::{Frame, TICK_GAP, layout as resolve};
use crate::flowchart::layout::node_label;
use crate::svg::{Canvas, DrawingOptions, check_xml, escape, num, text_width};

type Point = [f64; 2];
type Rect = [f64; 4];

const FONT: f64 = 13.0;
const SMALL_FONT: f64 = 10.0;
const DOT: f64 = 3.0;
const TICK: f64 = 3.0;
const GAP: f64 = 5.0;
/// Axis length past the last tick on each open end.
const OVERHANG: f64 = 20.0;

/// Exports math layouts. Use plzdiagram-export for other output formats.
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

/// Text with its reserved area. The anchor keeps the gap even when glyphs are narrower.
#[derive(Clone, Copy)]
struct Label {
    area: Rect,
    anchor: &'static str,
}

impl Label {
    fn new([x, y]: Point, anchor: &'static str, text: &str, font: f64) -> Self {
        let width = text_width(text, font);
        let left = match anchor {
            "start" => x,
            "end" => x - width,
            _ => x - width / 2.0,
        };
        Self {
            area: [left, y - font / 2.0, left + width, y + font / 2.0],
            anchor,
        }
    }

    fn draw(self, body: &mut String, attributes: &str, text: &str, font: f64, halo: &str) {
        let [x0, y0, x1, y1] = self.area;
        let x = match self.anchor {
            "start" => x0,
            "end" => x1,
            _ => (x0 + x1) / 2.0,
        };
        let [x, y, size] = [x, (y0 + y1) / 2.0 + font * 0.35, font].map(num);
        let _ = writeln!(
            body,
            r#"<text{attributes} x="{x}" y="{y}" text-anchor="{}" font-family="sans-serif" font-size="{size}" fill="currentColor" stroke="{halo}" stroke-width="3" paint-order="stroke">{}</text>"#,
            self.anchor,
            escape(text)
        );
    }
}

/// What labels keep clear of.
#[derive(Default)]
struct Obstacles {
    areas: Vec<Rect>,
    lines: Vec<[Point; 2]>,
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Clip the segment to the area on each axis and see whether anything is left.
fn crosses([a, b]: [Point; 2], area: Rect) -> bool {
    let (mut start, mut end) = (0.0f64, 1.0f64);
    for axis in 0..2 {
        let (lo, hi, delta) = (area[axis], area[axis + 2], b[axis] - a[axis]);
        if delta == 0.0 {
            if a[axis] <= lo || a[axis] >= hi {
                return false;
            }
            continue;
        }
        let (t0, t1) = ((lo - a[axis]) / delta, (hi - a[axis]) / delta);
        start = start.max(t0.min(t1));
        end = end.min(t0.max(t1));
    }
    start < end
}

impl Obstacles {
    /// Reserve the clearest candidate, preferring earlier ones on a tie.
    // shortcut: scans every obstacle per label, index them by position if thousands of labels get slow.
    fn place(&mut self, candidates: &[Label]) -> Label {
        let near = candidates[1..]
            .iter()
            .fold(candidates[0].area, |a, label| union(a, label.area));
        let areas: Vec<_> = self.areas.iter().filter(|&&a| overlaps(a, near)).collect();
        let lines: Vec<_> = self.lines.iter().filter(|&&l| crosses(l, near)).collect();
        let mut best = (usize::MAX, candidates[0]);
        for &label in candidates {
            // Text on text is unreadable. Text on a thin line still has its halo.
            let [x0, y0, x1, y1] = label.area;
            // Glyphs are smaller than the area reserved for them.
            let glyphs = [x0 + 2.0, y0 + 2.0, x1 - 2.0, y1 - 2.0];
            let cost = 4 * areas.iter().filter(|&&&a| overlaps(a, label.area)).count()
                + lines.iter().filter(|&&&l| crosses(l, glyphs)).count();
            if cost < best.0 {
                best = (cost, label);
            }
            if cost == 0 {
                break;
            }
        }
        self.areas.push(best.1.area);
        best.1
    }
}

fn union(a: Rect, b: Rect) -> Rect {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn point_candidates([x, y]: Point, text: &str, font: f64) -> Vec<Label> {
    let mut labels = Vec::new();
    for gap in [GAP, GAP + 10.0, GAP + 20.0] {
        let row = font / 2.0 + gap;
        let side = DOT + gap;
        for (dx, dy, anchor) in [
            (gap, -row, "start"),
            (-gap, -row, "end"),
            (gap, row, "start"),
            (-gap, row, "end"),
            (side, 0.0, "start"),
            (-side, 0.0, "end"),
            (0.0, -row, "middle"),
            (0.0, row, "middle"),
        ] {
            labels.push(Label::new([x + dx, y + dy], anchor, text, font));
        }
    }
    labels
}

fn segment_candidates([a, b]: [Point; 2], text: &str, font: f64) -> Vec<Label> {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let length = dx.hypot(dy).max(f64::MIN_POSITIVE);
    let normal = [dy / length, -dx / length];
    let width = text_width(text, font);
    let clearance = (normal[0].abs() * width + normal[1].abs() * font) / 2.0 + GAP;
    let mut labels = Vec::new();
    for along in [0.5, 0.35, 0.65, 0.2, 0.8] {
        for side in [clearance, -clearance] {
            let [nx, ny] = normal.map(|n| n * side);
            let center = [a[0] + dx * along + nx, a[1] + dy * along + ny];
            // Anchor beside steep segments so short text does not drift away.
            let (x, anchor) = match normal[0] * side.signum() {
                n if n > 0.5 => (center[0] - width / 2.0, "start"),
                n if n < -0.5 => (center[0] + width / 2.0, "end"),
                _ => (center[0], "middle"),
            };
            labels.push(Label::new([x, center[1]], anchor, text, font));
        }
    }
    labels
}

/// Candidate places for each tick value, skipping values another axis would strike through.
fn tick_labels(frame: &Frame, font: f64) -> Vec<(Vec<Label>, String)> {
    let [across, up] = &frame.axes;
    let widest = (across.lo..=across.hi)
        .map(|tick| text_width(&frame.tick_label(tick), font))
        .fold(0.0, f64::max);
    let stride = ((widest + 6.0) / TICK_GAP).ceil() as i64;
    let side = TICK + 3.0;
    let row = side + font / 2.0;
    let mut labels = Vec::new();
    let mut add = |tick, places: &[(Point, &'static str)]| {
        let text = frame.tick_label(tick);
        let candidates = places
            .iter()
            .map(|&(point, anchor)| Label::new(point, anchor, &text, font))
            .collect();
        labels.push((candidates, text));
    };
    let shared_zero = across.cross == 0 && up.cross == 0;
    if shared_zero {
        add(
            0,
            &[
                ([-side, row], "end"),
                ([side, row], "start"),
                ([-side, -row], "end"),
                ([side, -row], "start"),
            ],
        );
    }
    // A segment through a tick moves its value to one side.
    for tick in (across.lo..=across.hi).filter(|tick| tick % stride == 0) {
        if tick != across.cross || !shared_zero && up.cross == up.lo {
            let x = (tick - across.cross) as f64 * TICK_GAP;
            let places = [
                ([x, row], "middle"),
                ([x + side, row], "start"),
                ([x - side, row], "end"),
            ];
            // Moving a long value aside would leave it between two ticks.
            let short = text_width(&frame.tick_label(tick), font) < TICK_GAP / 2.0;
            add(tick, if short { &places } else { &places[..1] });
        }
    }
    for tick in up.lo..=up.hi {
        if tick != up.cross || !shared_zero && across.cross == across.lo {
            let y = (up.cross - tick) as f64 * TICK_GAP;
            add(
                tick,
                &[
                    ([-side, y], "end"),
                    ([-side, y - row], "end"),
                    ([-side, y + row], "end"),
                ],
            );
        }
    }
    labels
}

fn not_planar() -> Issue {
    Issue {
        code: "unsupported_geometry",
        path: "/geometry/dimension".into(),
        message: "Math SVG export draws 2d layouts only; this layout is 3d.".into(),
        hint: "Lay the diagram out with math::layout::layout, which returns 2d.".into(),
    }
}

/// Ticks and labels come from the spec, so a moved point would contradict them.
fn check_positions(layout: &ResolvedLayout, actual: &Scene<Point>) -> Result<(), Issue> {
    let expected = resolve(&layout.spec).map_err(|issues| {
        let mut issue = issues.into_iter().next().expect("failed layout has issues");
        issue.path = format!("/spec{}", issue.path);
        issue
    })?;
    let Geometry::Plane(expected) = expected.geometry else {
        return Err(not_planar());
    };
    let near = |a: &Point, b: &Point| (0..2).all(|i| (a[i] - b[i]).abs() < 0.01);
    let moved = |path: String| Issue {
        code: "invalid_geometry",
        path: format!("/geometry/scene/{path}"),
        message: "This position does not match the point coordinates in the spec.".into(),
        hint: "Change x and y in the spec, then resolve the layout again.".into(),
    };
    for (id, placement) in &actual.nodes {
        let point = expected.nodes[id].min;
        if !near(&placement.min, &point) || !near(&placement.max, &point) {
            return Err(moved(format!("nodes/{id}")));
        }
    }
    for (index, (route, line)) in actual.routes.iter().zip(&expected.routes).enumerate() {
        if route.len() != 2 || !route.iter().zip(line).all(|(a, b)| near(a, b)) {
            return Err(moved(format!("routes/{index}")));
        }
    }
    Ok(())
}

/// Draw the resolved scene, with optional additional page margins in CSS pixels.
pub fn draw(layout: &ResolvedLayout, canvas: &Canvas, margin: f64) -> Result<String, Issue> {
    draw_with_options(layout, canvas, margin, DrawingOptions::default())
}

/// Render a coordinate plane with optional presentation settings.
pub fn draw_with_options(
    layout: &ResolvedLayout,
    canvas: &Canvas,
    margin: f64,
    options: DrawingOptions<'_>,
) -> Result<String, Issue> {
    layout.check_geometry()?;
    let Geometry::Plane(scene) = &layout.geometry else {
        return Err(not_planar());
    };
    check_positions(layout, scene)?;
    let spec = &layout.spec;
    for (index, node) in spec.nodes.iter().enumerate() {
        check_xml(&node_label(node), format!("/spec/nodes/{index}/label"))?;
    }
    for (index, edge) in spec.edges.iter().enumerate() {
        check_xml(
            edge.label.as_deref().unwrap_or_default(),
            format!("/spec/edges/{index}/label"),
        )?;
    }

    let mut page = *canvas;
    let (mut line, mut axis_line) = (1.8, 1.0);
    if options.high_contrast {
        page.background = Some(if canvas.ink() == "white" {
            [0; 3]
        } else {
            [255; 3]
        });
        (line, axis_line) = (2.4, 1.6);
    }
    let text_scale = if options.large_text { 1.4 } else { 1.0 };
    let [font, small] = [FONT, SMALL_FONT].map(|size| size * text_scale);
    let halo = page
        .background
        .map_or("none".into(), |[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"));

    let points: Vec<_> = spec.nodes.iter().filter_map(coordinates).collect();
    let frame = Frame::new(&points);
    let [across, up] = &frame.axes;
    let start = |axis: &super::layout::Axis| {
        let open = if axis.lo < axis.cross { OVERHANG } else { 0.0 };
        (axis.lo - axis.cross) as f64 * TICK_GAP - open
    };
    let [left, bottom] = [start(across), -start(up)];
    let right = (across.hi - across.cross) as f64 * TICK_GAP + OVERHANG;
    let top = (up.cross - up.hi) as f64 * TICK_GAP - OVERHANG;

    let mut body = String::from(
        r#"<defs><marker id="math-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto"><path d="M0 1L10 5L0 9z" fill="currentColor"/></marker></defs>
"#,
    );
    let mut ticks = String::new();
    for x in (across.lo..=across.hi).filter(|&tick| tick != across.cross) {
        let x = num((x - across.cross) as f64 * TICK_GAP);
        let _ = write!(ticks, "M{x} {}V{}", num(-TICK), num(TICK));
    }
    for y in (up.lo..=up.hi).filter(|&tick| tick != up.cross) {
        let y = num((up.cross - y) as f64 * TICK_GAP);
        let _ = write!(ticks, "M{} {y}H{}", num(-TICK), num(TICK));
    }
    let _ = writeln!(
        body,
        r#"<g class="axes" fill="none" stroke="currentColor" stroke-width="{}" stroke-linecap="round">
<path d="M{} 0H{}" marker-end="url(#math-arrow)"/>
<path d="M0 {}V{}" marker-end="url(#math-arrow)"/>
<path d="{ticks}"/>
</g>"#,
        num(axis_line),
        num(left),
        num(right),
        num(bottom),
        num(top)
    );
    let _ = writeln!(
        body,
        r#"<g class="edges" fill="none" stroke="currentColor" stroke-width="{}" stroke-linecap="round">"#,
        num(line)
    );
    for route in &scene.routes {
        let [a, b] = [route[0], route[1]].map(|p| p.map(num).join(","));
        let _ = writeln!(body, r#"<polyline points="{a} {b}"/>"#);
    }
    body.push_str("</g>\n");

    let mut obstacles = Obstacles {
        lines: vec![[[left, 0.0], [right, 0.0]], [[0.0, bottom], [0.0, top]]],
        ..Default::default()
    };
    obstacles
        .lines
        .extend(scene.routes.iter().map(|route| [route[0], route[1]]));
    for placement in scene.nodes.values() {
        let [x, y] = placement.min;
        obstacles.areas.push([x - DOT, y - DOT, x + DOT, y + DOT]);
    }
    let x_name = Label::new([right + GAP, 0.0], "start", "x", small);
    let y_name = Label::new([0.0, top - GAP - small / 2.0], "middle", "y", small);
    for (candidates, text) in [
        (vec![x_name], "x".to_owned()),
        (vec![y_name], "y".to_owned()),
    ]
    .into_iter()
    .chain(tick_labels(&frame, small))
    {
        obstacles
            .place(&candidates)
            .draw(&mut body, "", &text, small, &halo);
    }

    // Points have fewer places to go than segments, so they choose first.
    let mut nodes = String::new();
    for node in &spec.nodes {
        let position = scene.nodes[&node.id].min;
        let text = node_label(node);
        let label = obstacles.place(&point_candidates(position, &text, font));
        let [x, y] = position.map(num);
        let _ = writeln!(
            nodes,
            r#"<g class="part node" data-node="{}" data-type="{}">
<circle cx="{x}" cy="{y}" r="{}" fill="currentColor"/>"#,
            escape(&node.id),
            escape(&node.kind),
            num(DOT)
        );
        label.draw(&mut nodes, "", &text, font, &halo);
        nodes.push_str("</g>\n");
    }
    for (index, (edge, route)) in spec.edges.iter().zip(&scene.routes).enumerate() {
        let Some(text) = edge.label.as_deref().filter(|text| !text.trim().is_empty()) else {
            continue;
        };
        let label = obstacles.place(&segment_candidates([route[0], route[1]], text, font));
        let attributes = format!(r#" class="edge-label" data-edge="{index}""#);
        label.draw(&mut body, &attributes, text, font, &halo);
    }
    body.push_str(&nodes);

    let mut bounds = obstacles
        .areas
        .iter()
        .fold([left, top, right, bottom], |a, &b| union(a, b));
    let center = (bounds[0] + bounds[2]) / 2.0;
    let mut baseline = bounds[3];
    let title = spec.title.as_deref().filter(|_| options.show_title);
    for (text, size, weight, path) in [
        (title, font * 1.25, "bold", "/spec/title"),
        (options.caption, font, "normal", "/options/caption"),
    ] {
        let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
            continue;
        };
        check_xml(text, path.into())?;
        let half = text_width(text, size) / 2.0;
        baseline += size + 8.0;
        bounds = union(
            bounds,
            [
                center - half,
                baseline - size,
                center + half,
                baseline + size * 0.4,
            ],
        );
        let _ = writeln!(
            body,
            r#"<text x="{}" y="{}" text-anchor="middle" font-family="sans-serif" font-size="{}" font-weight="{weight}" fill="currentColor">{}</text>"#,
            num(center),
            num(baseline),
            num(size),
            escape(text)
        );
    }

    let count = |n: usize, noun: &str| format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
    let summary = format!(
        "Coordinate plane with {} and {}",
        count(spec.nodes.len(), "point"),
        count(spec.edges.len(), "segment")
    );
    let title = title
        .filter(|text| !text.trim().is_empty())
        .unwrap_or(&summary);
    let [x0, x1, y0, y1] = [across.lo, across.hi, up.lo, up.hi].map(|tick| frame.tick_label(tick));
    let metadata = format!(
        "<title>{}</title>\n<desc>{summary}. x axis from {x0} to {x1}, y axis from {y0} to {y1}.</desc>\n",
        escape(title)
    );
    page.frame(bounds, &metadata, body, margin)
}
