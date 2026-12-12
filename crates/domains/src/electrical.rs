use std::sync::LazyLock;

use plzdiagram_core::Component;

use crate::Builtin;

pub mod layout;
pub mod svg;

pub const DOMAIN: Builtin = Builtin {
    id: "electrical",
    engine: None,
};

pub static CATALOG: LazyLock<Vec<Component>> = LazyLock::new(|| {
    [
        ("battery", ["positive", "negative"]),
        ("resistor", ["a", "b"]),
        ("led", ["anode", "cathode"]),
    ]
    .into_iter()
    .map(|(kind, ports)| Component {
        kind: kind.into(),
        ports: ports.into_iter().map(String::from).collect(),
    })
    .collect()
});

const LABEL_FONT: f64 = 10.0;
const LABEL_GAP: f64 = 4.0;

fn label_width(text: &str) -> f64 {
    text.chars().count() as f64 * LABEL_FONT
}
