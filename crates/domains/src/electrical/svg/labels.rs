//! Keep component labels clear of symbols, wires and previously placed text.
use super::{Bounds, GAP, Placement, Point, escape, num};
use plzdiagram_core::Scene;

#[derive(Clone, Copy, Debug)]
struct Rect {
    min: Point,
    max: Point,
}

impl Rect {
    fn overlaps(self, other: Self) -> bool {
        self.min[0] < other.max[0]
            && other.min[0] < self.max[0]
            && self.min[1] < other.max[1]
            && other.min[1] < self.max[1]
    }

    fn around([x, y]: Point, [w, h]: Point) -> Self {
        Self {
            min: [x - w, y - h],
            max: [x + w, y + h],
        }
    }

    fn padded(self, n: f64) -> Self {
        Self {
            min: self.min.map(|v| v - n),
            max: self.max.map(|v| v + n),
        }
    }

    fn center(self) -> Point {
        let [left, top] = self.min;
        let [right, bottom] = self.max;
        [(left + right) / 2., (top + bottom) / 2.]
    }
}

pub(super) struct Labels {
    occupied: Vec<Rect>,
}

impl Labels {
    pub(super) fn new(scene: &Scene<Point>) -> Self {
        let mut occupied: Vec<_> = scene
            .nodes
            .values()
            .map(|p| Rect {
                min: p.min,
                max: p.max,
            })
            .collect();
        for route in &scene.routes {
            for &[a, b] in route.array_windows() {
                occupied.push(Rect {
                    min: [a[0].min(b[0]), a[1].min(b[1])],
                    max: [a[0].max(b[0]), a[1].max(b[1])],
                });
            }
        }
        Self { occupied }
    }

    fn place(&mut self, part: &Placement<Point>, text: &str, font: f64) -> Rect {
        // Reserve a full em for wide glyphs. Use a taller line box than the
        // font size to leave space above accents and below descenders.
        let width: f64 = text
            .chars()
            .map(|c| match c {
                'M' | 'W' | 'm' | 'w' | '@' | '%' => 1.05,
                'A'..='Z' => 0.85,
                ' ' => 0.4,
                _ if c.is_ascii() => 0.7,
                _ => 1.05,
            })
            .sum();
        let half = [width * font / 2., 0.6 * font];
        let [left, top] = part.min;
        let [right, bottom] = part.max;
        let (x, y) = ((left + right) / 2., (top + bottom) / 2.);
        let dx = half[0] + GAP;
        let dy = half[1] + GAP;
        let positions = [
            [x, top - dy],
            [x, bottom + dy],
            [left - dx, y],
            [right + dx, y],
        ];
        let chosen = positions
            .into_iter()
            .map(|at| Rect::around(at, half))
            .find(|candidate| {
                // Include the widest junction radius, even in print mode.
                let padded = candidate.padded(3.5);
                self.occupied
                    .iter()
                    .all(|obstacle| !padded.overlaps(*obstacle))
            })
            .unwrap_or_else(|| {
                // Dense or imported scenes can block all four sides. Put the
                // label above its own column and grow the viewBox to fit it.
                let ceiling = self
                    .occupied
                    .iter()
                    .filter(|r| r.min[0] < x + dx && r.max[0] > x - dx)
                    .map(|r| r.min[1])
                    .fold(top, f64::min);
                Rect::around([x, ceiling - dy], half)
            });
        self.occupied.push(chosen);
        chosen
    }

    pub(super) fn draw(
        &mut self,
        part: &Placement<Point>,
        text: &str,
        font: f64,
        bounds: &mut Bounds,
    ) -> String {
        let area = self.place(part, text, font);
        bounds.add(area.min);
        bounds.add(area.max);
        let [x, y] = area.center().map(num);
        format!(
            "<text class=\"part-label\" x=\"{x}\" y=\"{y}\" text-anchor=\"middle\" dominant-baseline=\"middle\" \
             font-family=\"sans-serif\" font-size=\"{font}\" fill=\"currentColor\" stroke=\"none\">{}</text>\n",
            escape(text)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::electrical::layout::{layout, part_label};
    use plzdiagram_core::Geometry;
    use std::{fs, path::Path};

    #[test]
    fn choose_each_side_in_order_before_extending_the_column() {
        let part = Placement {
            min: [-20., -10.],
            max: [20., 10.],
            ports: Default::default(),
        };
        let mut labels = Labels { occupied: vec![] };
        // Each previous placement is now occupied, so the next one must move.
        let [above, below, left, right, overflow] =
            std::array::from_fn(|_| labels.place(&part, "R1", 10.));
        assert!(above.max[1] < part.min[1]);
        assert!(below.min[1] > part.max[1]);
        assert!(left.max[0] < part.min[0]);
        assert!(right.min[0] > part.max[0]);
        assert!(overflow.max[1] < above.min[1]);
    }

    #[test]
    fn labels_clear_every_symbol_wire_and_other_label() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        for dir in [
            "electrical",
            "electrical/school",
            "electrical/symbols",
            "demo",
        ] {
            let path = root.join(dir);
            if !path.exists() {
                continue;
            }
            for entry in fs::read_dir(path).unwrap() {
                let file = entry.unwrap().path();
                if file.extension().is_none_or(|ext| ext != "json")
                    || file.to_string_lossy().ends_with(".layout.json")
                {
                    continue;
                }
                let spec = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
                let result = layout(&spec).unwrap();
                let Geometry::Plane(scene) = &result.geometry else {
                    panic!()
                };
                for size in [10., 14.] {
                    let mut labels = Labels::new(scene);
                    let mut boxes = Vec::new();
                    for (id, part) in &scene.nodes {
                        let node = spec.nodes.iter().find(|n| &n.id == id).unwrap();
                        let area = labels.place(part, &part_label(node), size);
                        let context = format!("{} {id} at {size} units", file.display());
                        for symbol in scene.nodes.values() {
                            assert!(
                                !area.overlaps(Rect {
                                    min: symbol.min,
                                    max: symbol.max
                                }),
                                "{context}"
                            );
                        }
                        for route in &scene.routes {
                            for &[a, b] in route.array_windows() {
                                let wire = Rect {
                                    min: [a[0].min(b[0]), a[1].min(b[1])],
                                    max: [a[0].max(b[0]), a[1].max(b[1])],
                                };
                                assert!(!area.overlaps(wire.padded(1.125)), "{context}");
                            }
                        }
                        assert!(
                            boxes.iter().all(|other| !area.overlaps(*other)),
                            "{context}"
                        );
                        boxes.push(area);
                    }
                }
            }
        }
    }
}
