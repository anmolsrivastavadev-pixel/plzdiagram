use plzdiagram_domains::render_svg;
use std::{fs, path::Path};

#[test]
fn school_examples_are_valid_drawable_circuits() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/electrical/school");
    for name in [
        "lamps-series",
        "lamps-parallel",
        "switches-series",
        "switches-parallel",
        "branch-currents",
        "lamp-voltage",
        "resistance-network",
        "capacitors-parallel",
        "diode-bias",
        "inductor-current",
    ] {
        let json = fs::read(root.join(format!("{name}.json"))).unwrap();
        let spec = serde_json::from_slice(&json).unwrap();
        let image = render_svg(&spec).unwrap_or_else(|issues| panic!("{name}: {issues:#?}"));
        assert!(image.starts_with(b"<svg "), "{name}");
    }
}
