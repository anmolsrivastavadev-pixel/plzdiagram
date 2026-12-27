use plzdiagram_core::{ExportFormat, Exporter};
use plzdiagram_domains::electrical::{layout::layout, svg::SvgExporter};
use std::{env, fs, path::Path};

#[test]
fn milestone_examples_match_their_svgs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    for name in [
        "series-loop",
        "parallel",
        "voltage-divider",
        "rc",
        "meters",
        "wheatstone-bridge",
    ] {
        let input = fs::read(root.join(format!("{name}.json"))).unwrap();
        let spec = serde_json::from_slice(&input).unwrap();
        let scene = layout(&spec).unwrap_or_else(|issues| panic!("{name}: {issues:?}"));
        let svg =
            String::from_utf8(SvgExporter.export(&scene, ExportFormat::Svg).unwrap()).unwrap();
        let path = root.join(format!("{name}.svg"));
        if env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
            fs::write(&path, &svg).unwrap();
        }
        assert_eq!(
            svg,
            fs::read_to_string(&path).unwrap().replace("\r\n", "\n"),
            "{name}"
        );
    }
}
