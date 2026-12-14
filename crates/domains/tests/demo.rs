use plzdiagram_domains::{render_svg, validate};
use std::{env, fs, path::Path};

fn check_demo(name: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let input = fs::read(root.join(format!("{name}.json"))).unwrap();
    let spec = serde_json::from_slice(&input).unwrap();
    let issues = validate(&spec);
    assert!(issues.is_empty(), "{name}: {issues:?}");

    let bytes = render_svg(&spec).unwrap_or_else(|issues| panic!("{name}: {issues:?}"));
    let svg = String::from_utf8(bytes).unwrap();
    let path = root.join(format!("{name}.svg"));
    if env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(&path, &svg).unwrap();
    }
    assert_eq!(svg, fs::read_to_string(path).unwrap().replace("\r\n", "\n"));
}

#[test]
fn led_resistor() {
    check_demo("led_resistor");
}

#[test]
fn series_bulbs() {
    check_demo("series_bulbs");
}

#[test]
fn parallel_bulbs() {
    check_demo("parallel_bulbs");
}

#[test]
fn meters() {
    check_demo("meters");
}

#[test]
fn switch_capacitor() {
    check_demo("switch_capacitor");
}

#[test]
fn gallery_publishes_the_current_specs_and_drawings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let page = fs::read_to_string(root.join("docs/gallery.md")).unwrap();
    let mut count = 0;
    for entry in fs::read_dir(root.join("examples/demo")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let name = path.file_stem().unwrap().to_str().unwrap();
        let source = fs::read_to_string(&path).unwrap();
        let image = format!("](gallery/{name}.svg)");
        let link = format!("](../examples/demo/{name}.json)");
        let code = format!("```json\n{}\n```", source.trim());
        let section = page.split("\n## ").find(|s| s.contains(&link)).unwrap();
        assert!(
            section.contains(&image) && section.contains(&code),
            "{name}"
        );
        assert_eq!(
            fs::read(root.join(format!("docs/gallery/{name}.svg"))).unwrap(),
            fs::read(path.with_extension("svg")).unwrap(),
            "Rebuild {name} with python3 scripts/demo_gallery.py"
        );
        count += 1;
    }
    assert_eq!(page.matches("\n## ").count(), count);
}
