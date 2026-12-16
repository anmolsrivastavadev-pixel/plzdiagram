//! Check every example, including imported layout scenes and new subdirectories.
//! Regenerate with UPDATE_GOLDEN=1 cargo test --locked --test example_snapshots.
use plzdiagram_core::{DiagramSpec, ExportFormat, Exporter, ResolvedLayout};
use plzdiagram_domains::{electrical::svg::SvgExporter, render_svg};
use std::{env, fmt::Write, fs, path::Path};

// Stable FNV-1a fingerprints keep the manifest small alongside the full SVG
// goldens. Hash both inputs and results to catch changes to nonvisual fields.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

fn collect(root: &Path, dir: &Path, rows: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            collect(root, &path, rows);
            continue;
        }
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let name = path
            .strip_prefix(root)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        // Expected validator output next to a broken circuit, not a spec.
        if name.ends_with(".issues.json") {
            continue;
        }
        let input = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let result = if name.ends_with(".layout.json") {
            let scene: ResolvedLayout = serde_json::from_str(&input).unwrap();
            SvgExporter.export(&scene, ExportFormat::Svg).unwrap()
        } else {
            let spec: DiagramSpec = serde_json::from_str(&input).unwrap();
            match render_svg(&spec) {
                Ok(_) if name.starts_with("broken/") => panic!("{name} rendered"),
                Ok(bytes) => bytes,
                Err(issues) if name == "hello.json" => {
                    assert_eq!(issues[0].code, "unsupported_domain");
                    serde_json::to_vec(&issues).unwrap()
                }
                // Broken circuits must fail; fingerprint what render reports.
                Err(issues) if name.starts_with("broken/") => serde_json::to_vec(&issues).unwrap(),
                Err(issues) => panic!("{name}: {issues:?}"),
            }
        };
        let mut row = format!("{name} {:016x}", fingerprint(input.as_bytes()));
        write!(row, " {:016x}", fingerprint(&result)).unwrap();
        rows.push(row);
    }
}

#[test]
fn all_example_inputs_and_renderings_are_stable() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = base.join("../../examples");
    let mut rows = Vec::new();
    collect(&root, &root, &mut rows);
    rows.sort();
    // The school collection can be installed independently of the core examples.
    for school in [false, true] {
        let file = if school {
            if !root.join("electrical/school").exists() {
                continue;
            }
            "school.txt"
        } else {
            "examples.txt"
        };
        let path = base.join("tests/snapshots").join(file);
        let lines = rows
            .iter()
            .filter(|row| row.starts_with("electrical/school/") == school)
            .cloned()
            .collect::<Vec<_>>();
        let actual = lines.join("\n") + "\n";
        if env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
            fs::write(&path, &actual).unwrap();
        }
        assert_eq!(
            actual,
            fs::read_to_string(path).unwrap().replace("\r\n", "\n"),
            "{file}"
        );
    }
}
