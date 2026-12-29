//! Coordinates to drawing units, with equal scales so lengths and angles stay true.

use std::collections::BTreeMap;

use plzdiagram_core::{
    DiagramSpec, Domain, Geometry, Issue, Placement, ResolvedLayout, Scene, Version,
};

use super::coordinates;

/// Drawing units between neighbouring ticks.
pub(super) const TICK_GAP: f64 = 40.0;
const MAX_TICKS: f64 = 10.0;

/// One axis in whole tick steps: its range and where the other axis crosses it.
pub(super) struct Axis {
    pub lo: i64,
    pub hi: i64,
    pub cross: i64,
}

pub(super) struct Frame {
    pub step: f64,
    decimals: usize,
    pub axes: [Axis; 2],
}

impl Frame {
    pub fn new(points: &[[f64; 2]]) -> Self {
        let mut ranges = [0, 1].map(|axis| {
            let values = points.iter().map(|point| point[axis]);
            values
                .map(|value| [value, value])
                .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
                .unwrap_or_default()
        });
        let span =
            |ranges: &[[f64; 2]; 2]| (ranges[0][1] - ranges[0][0]).max(ranges[1][1] - ranges[1][0]);
        // Show zero unless reaching it would squeeze the points into a corner.
        let reach = match span(&ranges) {
            0.0 => f64::INFINITY,
            span => span,
        };
        for [lo, hi] in &mut ranges {
            if *lo > 0.0 && *lo <= reach {
                *lo = 0.0;
            } else if *hi < 0.0 && -*hi <= reach {
                *hi = 0.0;
            }
        }
        let span = match span(&ranges) {
            0.0 => MAX_TICKS,
            span => span,
        };
        // shortcut: steps stop at 0.000001, scale the input up to separate closer points.
        let (step, decimals) = (-6..=8)
            .flat_map(|power: i32| [1.0, 2.0, 5.0].map(|digit| (digit, power)))
            .map(|(digit, power)| {
                let scale = 10f64.powi(power.abs());
                if power < 0 {
                    (digit / scale, power.unsigned_abs() as usize)
                } else {
                    (digit * scale, 0)
                }
            })
            .find(|(step, _)| span / step <= MAX_TICKS + 1e-9)
            .unwrap_or((5e8, 0));
        let axes = ranges.map(|[lo, hi]| {
            // Absorb rounding such as 0.3 / 0.1 = 2.9999999999999996.
            let mut lo = (lo / step + 1e-9).floor() as i64;
            let mut hi = (hi / step - 1e-9).ceil() as i64;
            if lo >= hi {
                (lo, hi) = (lo - 1, lo + 1);
            }
            let cross = if lo <= 0 && hi >= 0 { 0 } else { lo };
            Axis { lo, hi, cross }
        });
        Self {
            step,
            decimals,
            axes,
        }
    }

    /// The axes cross at the scene origin, with y pointing down as in every scene.
    pub fn place(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [across, up] = &self.axes;
        [
            (x / self.step - across.cross as f64) * TICK_GAP,
            (up.cross as f64 - y / self.step) * TICK_GAP,
        ]
    }

    /// The value at a tick, without trailing zeros.
    pub fn tick_label(&self, tick: i64) -> String {
        let text = format!("{:.*}", self.decimals, tick as f64 * self.step);
        if self.decimals == 0 {
            return text;
        }
        text.trim_end_matches('0').trim_end_matches('.').into()
    }
}

/// Place every point at its coordinates and join them with straight segments.
pub fn layout(spec: &DiagramSpec) -> Result<ResolvedLayout, Vec<Issue>> {
    let issues = super::ENGINE.validate(spec);
    if !issues.is_empty() {
        return Err(issues);
    }
    let points: Vec<_> = spec.nodes.iter().filter_map(coordinates).collect();
    let frame = Frame::new(&points);
    let nodes: BTreeMap<_, _> = spec
        .nodes
        .iter()
        .zip(points)
        .map(|(node, point)| {
            let position = frame.place(point);
            let placement = Placement {
                min: position,
                max: position,
                ports: BTreeMap::new(),
            };
            (node.id.clone(), placement)
        })
        .collect();
    let routes = spec
        .edges
        .iter()
        .map(|edge| vec![nodes[&edge.from].min, nodes[&edge.to].min])
        .collect();
    Ok(ResolvedLayout {
        version: Version::Draft1,
        spec: spec.clone(),
        geometry: Geometry::Plane(Scene { nodes, routes }),
    })
}
