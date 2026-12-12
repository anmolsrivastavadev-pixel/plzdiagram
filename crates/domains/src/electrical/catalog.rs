use plzdiagram_core::Component;
use std::sync::LazyLock;

#[derive(Debug, Copy, Clone)]
pub enum Argument {
    Number,
    Positive,
    NonNegative,
    Count,
    Fraction,
    Choice(&'static [&'static str]),
    Across,
}

pub struct Part {
    pub kind: &'static str,
    pub ports: &'static [&'static str],
    pub props: &'static [(&'static str, Argument)],
}

use Argument::*;
const AB: &[&str] = &["a", "b"];
const POLAR: &[&str] = &["positive", "negative"];
const DIODE: &[&str] = &["anode", "cathode"];
const MODE: Argument = Choice(&["dc", "ac"]);

pub static PARTS: &[Part] = &[
    Part {
        kind: "battery",
        ports: POLAR,
        props: &[
            ("voltage_v", NonNegative),
            ("cells", Count),
            ("capacity_ah", Positive),
            ("internal_resistance_ohm", NonNegative),
        ],
    },
    Part {
        kind: "resistor",
        ports: AB,
        props: &[
            ("resistance_ohm", NonNegative),
            ("power_w", Positive),
            ("tolerance", Fraction),
        ],
    },
    Part {
        kind: "capacitor",
        ports: AB,
        props: &[
            ("capacitance_f", Positive),
            ("rated_voltage_v", Positive),
            ("tolerance", Fraction),
        ],
    },
    Part {
        kind: "inductor",
        ports: AB,
        props: &[
            ("inductance_h", Positive),
            ("resistance_ohm", NonNegative),
            ("tolerance", Fraction),
        ],
    },
    Part {
        kind: "switch",
        ports: AB,
        props: &[("state", Choice(&["open", "closed"]))],
    },
    Part {
        kind: "lamp",
        ports: AB,
        props: &[
            ("voltage_v", NonNegative),
            ("power_w", Positive),
            ("resistance_ohm", NonNegative),
        ],
    },
    Part {
        kind: "led",
        ports: DIODE,
        props: &[
            (
                "color",
                Choice(&[
                    "red",
                    "orange",
                    "yellow",
                    "green",
                    "blue",
                    "violet",
                    "white",
                    "infrared",
                    "ultraviolet",
                ]),
            ),
            ("forward_voltage_v", Positive),
            ("current_a", Positive),
        ],
    },
    Part {
        kind: "diode",
        ports: DIODE,
        props: &[
            ("forward_voltage_v", NonNegative),
            ("rated_current_a", Positive),
        ],
    },
    Part {
        kind: "ground",
        ports: &["gnd"],
        props: &[("symbol", Choice(&["earth", "chassis", "signal"]))],
    },
    Part {
        kind: "ammeter",
        ports: POLAR,
        props: &[
            ("mode", MODE),
            ("range_a", Positive),
            ("reading_a", Number),
            ("internal_resistance_ohm", NonNegative),
        ],
    },
    Part {
        kind: "voltmeter",
        ports: POLAR,
        props: &[
            ("across", Across),
            ("mode", MODE),
            ("range_v", Positive),
            ("reading_v", Number),
            ("input_resistance_ohm", Positive),
        ],
    },
    // Preserve the whole-node placeholder used by the core endpoint examples.
    Part {
        kind: "custom",
        ports: &[],
        props: &[],
    },
];

/// Port view for the shared core validator and layout consumers.
pub static CATALOG: LazyLock<Vec<Component>> = LazyLock::new(|| {
    PARTS
        .iter()
        .map(|part| Component {
            kind: part.kind.into(),
            ports: part.ports.iter().map(|s| (*s).into()).collect(),
        })
        .collect()
});
