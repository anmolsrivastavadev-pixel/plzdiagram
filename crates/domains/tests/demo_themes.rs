//! Keep geometry, spoken descriptions and printed versions of the demos in sync.
use plzdiagram_core::{DiagramSpec, Geometry};
use plzdiagram_domains::{
    electrical::{
        layout::layout,
        svg::{DrawingOptions, Theme, draw_with_options},
    },
    svg::Canvas,
};
use std::{env, fs, path::Path};

#[test]
fn every_demo_is_identifiable_in_all_three_themes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for entry in fs::read_dir(root.join("../../examples/demo")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let spec: DiagramSpec = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let scene = layout(&spec).unwrap();
        for (name, theme, ink, paper, stroke) in [
            ("light", Theme::LIGHT, "black", "white", "1.5"),
            ("dark", Theme::DARK, "white", "#111827", "1.5"),
            ("print", Theme::PRINT, "black", "white", "2.25"),
        ] {
            let options = DrawingOptions {
                theme: Some(theme),
                ..Default::default()
            };
            let svg = draw_with_options(&scene, &Canvas::default(), 0., options).unwrap();
            assert!(svg.contains(&format!(r#"color="{ink}""#)));
            assert!(svg.contains(&format!(r#"fill="{paper}""#)));
            assert!(svg.contains(&format!(
                r#"class="wires" fill="none" stroke="currentColor" stroke-width="{stroke}""#
            )));
            assert!(svg.contains(r#"role="img""#));
            let title = svg
                .split_once("<title>")
                .unwrap()
                .1
                .split_once("</title>")
                .unwrap()
                .0;
            assert!(!title.trim().is_empty());
            let desc = svg
                .split_once("<desc>")
                .unwrap()
                .1
                .split_once("</desc>")
                .unwrap()
                .0;
            for part in &spec.nodes {
                assert!(
                    desc.contains(&part.id),
                    "{path:?} missing {} in {desc}",
                    part.id
                );
                assert!(
                    svg.contains(&format!(">{} ", part.id))
                        || svg.contains(&format!(">{}</text>", part.id)),
                    "{path:?} missing label for {}",
                    part.id
                );
            }

            // The default demo goldens double as the light-theme references.
            let golden = if name == "light" {
                path.with_extension("svg")
            } else if path.file_stem().unwrap() == "meters" {
                let golden = root.join(format!("tests/snapshots/meters-{name}.svg"));
                if env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
                    fs::write(&golden, &svg).unwrap();
                }
                golden
            } else {
                continue;
            };
            assert_eq!(
                svg,
                fs::read_to_string(golden).unwrap().replace("\r\n", "\n")
            );
        }
    }
}

#[test]
fn all_example_parts_and_wire_bends_stay_on_the_grid() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for manifest in [
        include_str!("snapshots/examples.txt"),
        include_str!("snapshots/school.txt"),
    ] {
        for row in manifest.lines() {
            let name = row.split_whitespace().next().unwrap();
            if name.ends_with(".layout.json") || name == "hello.json" {
                continue;
            }
            let input = fs::read(root.join(name)).unwrap();
            let spec = serde_json::from_slice(&input).unwrap();
            let Geometry::Plane(scene) = layout(&spec).unwrap().geometry else {
                panic!("expected a 2D drawing for {name}")
            };
            for (id, part) in &scene.nodes {
                for axis in 0..2 {
                    let center = (part.max[axis] + part.min[axis]) / 2.;
                    assert_eq!(center % 20., 0., "{name} {id}");
                    assert_eq!(part.min[axis] % 10., 0., "{name} {id}");
                    assert_eq!(part.max[axis] % 10., 0., "{name} {id}");
                }
                assert!(
                    part.ports.values().flatten().all(|v| v % 20. == 0.),
                    "{name} {id}"
                );
            }
            for route in scene.routes {
                assert!(route.iter().flatten().all(|v| v % 20. == 0.), "{name}");
                for [a, b] in route.array_windows() {
                    assert_ne!(a[0] == b[0], a[1] == b[1], "{name} {a:?} to {b:?}");
                }
            }
        }
    }
}
