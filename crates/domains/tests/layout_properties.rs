//! Generate valid series-parallel trees directly, with a seed per failing case.
//! The generator's net IDs distinguish shared rails from accidental contact.
use plzdiagram_core::{DiagramSpec, Edge, Geometry, Node};
use plzdiagram_domains::{electrical::layout::layout, render_svg, validate};
use std::collections::BTreeMap;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn generate(seed: u64) -> (DiagramSpec, Vec<usize>) {
    let mut rng = Rng(seed);
    let mut spec = DiagramSpec {
        version: Default::default(),
        domain: "electrical".into(),
        title: None,
        nodes: vec![Node {
            id: "B".into(),
            kind: "battery".into(),
            label: None,
            props: BTreeMap::new(),
        }],
        edges: vec![],
    };

    // Each pair is a pending two-terminal load. Expand a random load into
    // two in series (new net) or two in parallel (same pair of nets).
    let mut loads = vec![(0, 1)];
    let mut nets = vec![
        vec!["B.positive".to_string()],
        vec!["B.negative".to_string()],
    ];
    for _ in 0..rng.below(24) {
        let slot = rng.below(loads.len());
        let (a, b) = loads[slot];
        if rng.below(2) == 0 {
            loads.push((a, b));
        } else {
            let middle = nets.len();
            nets.push(vec![]);
            loads[slot] = (a, middle);
            loads.push((middle, b));
        }
    }

    let kinds = ["resistor", "capacitor", "inductor", "switch", "lamp"];
    for (i, (a, b)) in loads.into_iter().enumerate() {
        let id = format!("P{i}");
        let pins = if rng.below(2) == 0 {
            ["a", "b"]
        } else {
            ["b", "a"]
        };
        for (net, pin) in [a, b].into_iter().zip(pins) {
            nets[net].push(format!("{id}.{pin}"));
        }
        spec.nodes.push(Node {
            id,
            kind: kinds[rng.below(kinds.len())].into(),
            label: (rng.below(5) == 0).then(|| "Wide display text".to_string()),
            props: BTreeMap::new(),
        });
    }

    let mut owners = vec![];
    for (net, pins) in nets.iter().enumerate() {
        // A random spanning tree joins the pins of this net without cycles.
        for i in 1..pins.len() {
            let mut from = pins[i].clone();
            let mut to = pins[rng.below(i)].clone();
            if rng.below(2) == 0 {
                std::mem::swap(&mut from, &mut to);
            }
            spec.edges.push(Edge {
                from,
                to,
                label: None,
            });
            owners.push(net);
        }
    }
    (spec, owners)
}

#[test]
fn generated_layouts_keep_parts_and_unrelated_wires_apart() {
    for seed in 1..=256 {
        let (spec, owners) = generate(seed);
        let issues = validate(&spec);
        assert!(
            issues.is_empty(),
            "invalid generator seed {seed}: {issues:?}"
        );
        let resolved = layout(&spec).unwrap_or_else(|err| panic!("seed {seed}: {err:?}"));
        resolved
            .check_geometry()
            .unwrap_or_else(|err| panic!("seed {seed}: {err:?}"));
        let Geometry::Plane(scene) = resolved.geometry else {
            panic!("seed {seed} expected 2D")
        };
        let boxes: Vec<_> = scene.nodes.iter().collect();
        for (i, (name, a)) in boxes.iter().enumerate() {
            for (other, b) in &boxes[i + 1..] {
                let separate = (0..2).any(|k| a.max[k] <= b.min[k] || a.min[k] >= b.max[k]);
                assert!(separate, "seed {seed}: {name} overlaps {other}");
            }
        }
        for (i, route) in scene.routes.iter().enumerate() {
            for pair in route.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(
                    a != b && (a[0] == b[0] || a[1] == b[1]),
                    "seed {seed}: {pair:?}"
                );
                for (name, part) in &scene.nodes {
                    let clear = (0..2)
                        .any(|k| a[k].max(b[k]) <= part.min[k] || a[k].min(b[k]) >= part.max[k]);
                    assert!(clear, "seed {seed}: edge {i} passes through {name}");
                }
                for (j, other) in scene.routes[..i].iter().enumerate() {
                    if owners[i] == owners[j] {
                        continue;
                    }
                    for segment in other.windows(2) {
                        let (c, d) = (segment[0], segment[1]);
                        let separate = (0..2).any(|k| {
                            a[k].max(b[k]) < c[k].min(d[k]) || a[k].min(b[k]) > c[k].max(d[k])
                        });
                        assert!(separate, "seed {seed}: wires {i} and {j} touch");
                    }
                }
            }
        }
    }
}

#[test]
fn generated_wires_missing_a_pin_report_the_endpoint_and_offer_a_repair() {
    for seed in 1..=256 {
        let (mut spec, _) = generate(seed);
        let index = seed as usize % spec.edges.len();
        let field = if seed % 2 == 0 { "from" } else { "to" };
        let edge = &mut spec.edges[index];
        let endpoint = if field == "from" {
            &mut edge.from
        } else {
            &mut edge.to
        };
        let original = endpoint.clone();
        endpoint.truncate(original.find('.').unwrap());

        let issues = render_svg(&spec).unwrap_err();
        let issue = issues
            .iter()
            .find(|i| i.code == "missing_port")
            .unwrap_or_else(|| panic!("seed {seed}: {issues:?}"));
        assert_eq!(issue.path, format!("/edges/{index}/{field}"), "seed {seed}");
        assert!(issue.hint.contains(&original), "seed {seed}: {issue:?}");
    }
}
