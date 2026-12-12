use plzdiagram_domains::electrical::layout::layout;
use plzdiagram_export::{
    ExportFormat::{Png, Svg},
    ExportOptions, Exporter,
};
use resvg::tiny_skia::Pixmap;
use std::{fs, path::Path};

#[test]
fn electrical_demos_match_svg_and_png_goldens() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical");
    let options = ExportOptions::default();
    for name in [
        "series-loop",
        "parallel",
        "nested-parallel",
        "meters",
        "switch-lamp",
    ] {
        let path = root.join(name);
        let spec = serde_json::from_slice(&fs::read(path.with_extension("json")).unwrap()).unwrap();
        let scene = layout(&spec).unwrap();
        let svg = String::from_utf8(options.export(&scene, Svg).unwrap()).unwrap();
        let png = options.export(&scene, Png).unwrap();
        let vector = path.with_extension("svg");
        let raster = path.with_extension("png");
        if std::env::var("UPDATE_GOLDEN").as_deref() == Ok("1") {
            fs::write(&vector, &svg).unwrap();
            fs::write(&raster, &png).unwrap();
        }
        assert_eq!(
            svg,
            fs::read_to_string(vector).unwrap().replace("\r\n", "\n"),
            "{name}.svg"
        );
        // Compare pixels rather than compression, allowing small antialiasing
        // differences between architectures with the bundled font.
        let actual = Pixmap::decode_png(&png).unwrap();
        let expected = Pixmap::load_png(raster).unwrap();
        assert_eq!(
            (actual.width(), actual.height()),
            (expected.width(), expected.height()),
            "{name}.png"
        );
        let changed = actual
            .pixels()
            .iter()
            .zip(expected.pixels())
            .filter(|(a, b)| {
                [
                    a.red().abs_diff(b.red()),
                    a.green().abs_diff(b.green()),
                    a.blue().abs_diff(b.blue()),
                    a.alpha().abs_diff(b.alpha()),
                ]
                .into_iter()
                .any(|d| d > 4)
            })
            .count();
        assert!(
            changed <= actual.pixels().len() / 10000,
            "{name}.png changed at {changed} pixels"
        );
    }
}
