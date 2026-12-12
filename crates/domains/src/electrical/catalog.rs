//! The input catalog drives both the validator and the generated contract.

#[derive(Debug, Copy, Clone)]
pub enum Argument {
    Number,
    Positive,
    NonNegative,
    Count,
    Fraction,
    Choice(&'static [&'static str]),
    Pins,
    Across,
}

impl Argument {
    pub fn required(self) -> bool {
        matches!(self, Self::Pins | Self::Across)
    }
}

pub struct Part {
    pub kinds: &'static [&'static str],
    /// Each group is a separate section for tracing a measurement, e.g. a winding.
    /// A singleton is an exposed pin with no through path.
    pub sections: &'static [&'static [&'static str]],
    pub props: &'static [(&'static str, Argument)],
    pub sense: Option<[&'static str; 2]>,
    pub series: Option<[&'static str; 2]>,
}

impl Part {
    pub fn ports(&self) -> impl Iterator<Item = &'static str> {
        self.sections.iter().flat_map(|s| s.iter().copied())
    }
}

const fn part(
    kinds: &'static [&'static str],
    sections: &'static [&'static [&'static str]],
    props: &'static [(&'static str, Argument)],
) -> Part {
    Part {
        kinds,
        sections,
        props,
        sense: None,
        series: None,
    }
}

use Argument::*;

const AB: &[&[&str]] = &[&["a", "b"]];
const POLAR: &[&[&str]] = &[&["pos", "neg"]];
const DIODE: &[&[&str]] = &[&["anode", "cathode"]];
const PROBES: &[&[&str]] = &[&["pos"], &["neg"]];
const WAVE: Argument = Choice(&["sine", "square", "triangle", "sawtooth"]);
const STATE: Argument = Choice(&["open", "closed"]);
const MODE: Argument = Choice(&["dc", "ac"]);
const VOLTAGE: (&str, Argument) = ("voltage_v", NonNegative);
const RESISTANCE: (&str, Argument) = ("resistance_ohm", NonNegative);
const POWER: (&str, Argument) = ("power_w", Positive);
const TOLERANCE: (&str, Argument) = ("tolerance", Fraction);
const ACROSS: (&str, Argument) = ("across", Across);
const LEADS: Option<[&str; 2]> = Some(["pos", "neg"]);

pub static CATALOG: &[Part] = &[
    // Sources and references
    part(
        &["cell"],
        POLAR,
        &[VOLTAGE, ("internal_resistance_ohm", NonNegative)],
    ),
    part(
        &["battery"],
        POLAR,
        &[
            VOLTAGE,
            ("cells", Count),
            ("capacity_ah", Positive),
            ("internal_resistance_ohm", NonNegative),
        ],
    ),
    part(&["dc_voltage_source"], POLAR, &[("voltage_v", Number)]),
    part(&["dc_current_source"], POLAR, &[("current_a", Number)]),
    part(
        &["ac_voltage_source"],
        POLAR,
        &[
            ("rms_v", NonNegative),
            ("frequency_hz", Positive),
            ("phase_deg", Number),
            ("waveform", WAVE),
        ],
    ),
    part(
        &["ac_current_source"],
        POLAR,
        &[
            ("rms_a", NonNegative),
            ("frequency_hz", Positive),
            ("phase_deg", Number),
            ("waveform", WAVE),
        ],
    ),
    part(
        &["signal_generator"],
        &[&["out", "ref"]],
        &[
            ("peak_to_peak_v", NonNegative),
            ("offset_v", Number),
            ("frequency_hz", Positive),
            ("waveform", WAVE),
        ],
    ),
    part(
        &["solar_cell"],
        POLAR,
        &[
            ("open_circuit_v", NonNegative),
            ("short_circuit_a", NonNegative),
        ],
    ),
    part(
        &["ground"],
        &[&["gnd"]],
        &[("symbol", Choice(&["earth", "chassis", "signal"]))],
    ),
    part(&["junction", "terminal", "test_point"], &[&["pin"]], &[]),
    // Passive components and sensors
    part(&["resistor"], AB, &[RESISTANCE, POWER, TOLERANCE]),
    part(
        &["variable_resistor", "rheostat"],
        AB,
        &[RESISTANCE, ("position", Fraction), POWER],
    ),
    part(
        &["potentiometer"],
        &[&["a", "wiper", "b"]],
        &[
            RESISTANCE,
            ("position", Fraction),
            ("taper", Choice(&["linear", "log"])),
        ],
    ),
    part(
        &["thermistor"],
        AB,
        &[
            RESISTANCE,
            ("coefficient", Choice(&["ntc", "ptc"])),
            ("temperature_c", Number),
        ],
    ),
    part(&["ldr"], AB, &[RESISTANCE, ("illuminance_lx", NonNegative)]),
    part(
        &["capacitor", "variable_capacitor"],
        AB,
        &[
            ("capacitance_f", Positive),
            ("rated_voltage_v", Positive),
            TOLERANCE,
        ],
    ),
    part(
        &["polarized_capacitor"],
        POLAR,
        &[
            ("capacitance_f", Positive),
            ("rated_voltage_v", Positive),
            TOLERANCE,
        ],
    ),
    part(
        &["inductor", "solenoid"],
        AB,
        &[("inductance_h", Positive), RESISTANCE, TOLERANCE],
    ),
    part(
        &["transformer"],
        &[&["p1", "p2"], &["s1", "s2"]],
        &[
            ("primary_turns", Count),
            ("secondary_turns", Count),
            ("coupling", Fraction),
        ],
    ),
    part(
        &["crystal"],
        AB,
        &[("frequency_hz", Positive), ("load_capacitance_f", Positive)],
    ),
    part(&["microphone"], POLAR, &[("impedance_ohm", Positive)]),
    // Control and protection
    part(&["switch"], AB, &[("state", STATE)]),
    part(&["push_button"], AB, &[("normal", STATE), ("state", STATE)]),
    part(
        &["spdt_switch"],
        &[&["common", "a", "b"]],
        &[("position", Choice(&["a", "off", "b"]))],
    ),
    part(
        &["dpdt_switch"],
        &[&["common1", "a1", "b1"], &["common2", "a2", "b2"]],
        &[("position", Choice(&["a", "off", "b"]))],
    ),
    part(
        &["relay"],
        &[&["coil1", "coil2"], &["common", "no", "nc"]],
        &[
            ("coil_voltage_v", Positive),
            ("state", Choice(&["energized", "released"])),
        ],
    ),
    part(
        &["fuse"],
        AB,
        &[
            ("rated_current_a", Positive),
            ("state", Choice(&["intact", "blown"])),
        ],
    ),
    part(
        &["circuit_breaker"],
        AB,
        &[
            ("rated_current_a", Positive),
            ("state", Choice(&["open", "closed", "tripped"])),
        ],
    ),
    // Loads and semiconductors
    part(&["lamp", "heater"], AB, &[VOLTAGE, POWER, RESISTANCE]),
    part(
        &["motor", "generator"],
        POLAR,
        &[VOLTAGE, POWER, ("speed_rpm", NonNegative), ("mode", MODE)],
    ),
    part(
        &["buzzer", "bell"],
        POLAR,
        &[VOLTAGE, ("frequency_hz", Positive)],
    ),
    part(&["speaker"], POLAR, &[("impedance_ohm", Positive), POWER]),
    part(
        &["diode", "schottky_diode", "photodiode"],
        DIODE,
        &[
            ("forward_voltage_v", NonNegative),
            ("rated_current_a", Positive),
        ],
    ),
    part(
        &["zener_diode"],
        DIODE,
        &[("zener_voltage_v", Positive), POWER],
    ),
    part(
        &["led"],
        DIODE,
        &[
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
    ),
    part(
        &["npn", "pnp"],
        &[&["base", "collector", "emitter"]],
        &[("gain", Positive)],
    ),
    part(
        &["nmos", "pmos"],
        &[&["gate"], &["drain", "source"]],
        &[("threshold_v", Number), ("on_resistance_ohm", NonNegative)],
    ),
    part(
        &["thyristor"],
        &[&["gate"], &["anode", "cathode"]],
        &[("rated_current_a", Positive)],
    ),
    part(
        &["op_amp", "comparator"],
        &[
            &["non_inverting"],
            &["inverting"],
            &["out"],
            &["vcc", "vee"],
        ],
        &[("gain", Positive)],
    ),
    part(
        &["voltage_regulator"],
        &[&["in", "out", "gnd"]],
        &[("output_v", Number), ("rated_current_a", Positive)],
    ),
    part(
        &[
            "and_gate",
            "or_gate",
            "xor_gate",
            "nand_gate",
            "nor_gate",
            "xnor_gate",
        ],
        &[&["a"], &["b"], &["out"]],
        &[],
    ),
    part(&["not_gate", "buffer"], &[&["in"], &["out"]], &[]),
    part(&["ic"], &[], &[("pins", Pins)]),
    // Instruments. Voltage inputs never provide a path for another meter.
    Part {
        sense: LEADS,
        ..part(
            &["voltmeter"],
            PROBES,
            &[
                ACROSS,
                ("mode", MODE),
                ("range_v", Positive),
                ("reading_v", Number),
                ("input_resistance_ohm", Positive),
            ],
        )
    },
    Part {
        sense: LEADS,
        ..part(
            &["ohmmeter"],
            PROBES,
            &[
                ACROSS,
                ("range_ohm", Positive),
                ("reading_ohm", NonNegative),
            ],
        )
    },
    Part {
        sense: LEADS,
        ..part(
            &["oscilloscope"],
            PROBES,
            &[
                ACROSS,
                ("volts_per_div", Positive),
                ("seconds_per_div", Positive),
            ],
        )
    },
    Part {
        series: LEADS,
        ..part(
            &["ammeter", "galvanometer"],
            POLAR,
            &[
                ("mode", MODE),
                ("range_a", Positive),
                ("reading_a", Number),
                ("internal_resistance_ohm", NonNegative),
            ],
        )
    },
    Part {
        sense: Some(["v_pos", "v_neg"]),
        series: Some(["i_pos", "i_neg"]),
        ..part(
            &["wattmeter"],
            &[&["v_pos"], &["v_neg"], &["i_pos", "i_neg"]],
            &[ACROSS, ("range_w", Positive), ("reading_w", Number)],
        )
    },
];

pub fn lookup(kind: &str) -> Option<&'static Part> {
    CATALOG.iter().find(|part| part.kinds.contains(&kind))
}
