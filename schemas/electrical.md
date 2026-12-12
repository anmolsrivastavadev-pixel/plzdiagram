# Writing an electrical diagram

Start with `"domain": "electrical"` and the [component reference](electrical-components.md).
This draft describes a schematic. It checks how components connect and leaves
placement, wire routing and simulation to other stages.

## A voltmeter across one resistor

```json
{
  "domain": "electrical",
  "nodes": [
    {"id": "B", "type": "battery", "props": {"voltage_v": 9}},
    {"id": "R", "type": "resistor", "props": {"resistance_ohm": 4700}},
    {"id": "V", "type": "voltmeter", "props": {"across": ["R"]}}
  ],
  "edges": [
    {"from": "B.pos", "to": "R.a"},
    {"from": "R.b", "to": "B.neg"},
    {"from": "V.pos", "to": "B.pos"},
    {"from": "V.neg", "to": "R.b"}
  ]
}
```

`V.pos` and `R.a` are on the same net through `B.pos`. The other probe
shares a net with `R.b`. The validator uses these connections to verify that
the voltmeter spans `R`. Using `across` alone creates no wires.

Run a [two-resistor example](../examples/electrical/meters.json) with
`plzdiagram validate examples/electrical/meters.json`. A valid input prints
`[]`. See also [parallel lamps](../examples/electrical/parallel.json) and
[a transistor driving an LED](../examples/electrical/led.json).

## Nodes, pins and values

- Give every node a unique, case-sensitive `id`. IDs and pin names contain
  one or more ASCII letters, digits, hyphens or underscores. Use `label` for
  human-readable text, including symbols like `R₁` or `4.7 kΩ`.
- Use the exact `type`, pins and `props` keys from the reference. To draw
  an IC with its own pin names, use a node such as
  `{"id":"U1","type":"ic","label":"Timer","props":{"pins":["VCC","GND","OUT"]}}`.
  Its pins are distinct and have no assumed internal connections.
- Omit unknown numerical values. A missing value means unspecified. Use
  numbers in the units of the key, for example `"capacitance_f": 1e-7`
  for 100 nF. `_v`, `_a`, `_w`, `_ohm`, `_f`, `_h` and `_hz` mean volts,
  amperes, watts, ohms, farads, henries and hertz. `_ah` means ampere-hours,
  `_c` degrees Celsius, `_deg` degrees, `_lx` lux and `_rpm` revolutions
  per minute. Scope scales are volts and seconds per division.
- Use `0.05` for 5% tolerance. For adjustable resistors, resistance is the
  full value and position is the fraction of travel from a to b. A battery's
  voltage is the total across its cells. Source polarity is relative to
  `pos` and `neg`, with positive source current leaving `pos`.
- Readings are optional annotations. The validator does not compute them,
  enforce component ratings or require a powered, closed circuit.

## Wires and nets

Each edge connects two explicit `id.pin` endpoints. Direction and edge order
do not affect connectivity. A net consists of pins linked by any number of
wires. Reuse a pin to branch or insert a `junction` and connect wires to its
`pin`. Wire labels and matching ground symbols never merge nets implicitly.
Repeated wires and wires from a pin to itself are errors. Ordinary unused pins
are allowed in partial schematics.

## Measurements

| Instrument | Wiring rule |
| --- | --- |
| Voltmeter, ohmmeter, oscilloscope | Wire `pos` and `neg` to distinct nets and supply `props.across`. |
| Ammeter, galvanometer | Break a wire and connect its ends to `pos` and `neg`. Current entering `pos` is positive. |
| Wattmeter | Wire `v_pos` and `v_neg` across the load with `props.across`. Put `i_pos` and `i_neg` in series. Both checks apply. |

**Parallel measurement.** List one or more distinct component IDs in the
order traversed from the positive probe to the negative probe. For a chain
use `"across": ["R1", "R2"]`. Omit junctions and wires. For parallel branches
choose one path between the probes. Reversing the leads also reverses the
path order. Either terminal of an ordinary two-pin component can be the
entry. Each step must leave through another net in the same section of the
part. A path can span one transformer winding, for example, but cannot jump
from primary to secondary. Switch state and diode bias do not change this
structural check. Voltage probes cannot serve as a through path.

**Series measurement.** Each lead must share its net with another terminal.
At least one end must have exactly one other terminal so the meter can sit
before a branch or in one branch. Junctions, test points and voltage probes
do not count as branches. A meter directly bridging a component section or
with both leads on the same net fails validation. These checks describe
local topology and cannot prove the behavior of the entire circuit.

## Errors and extension

The [input schema](spec.schema.json) checks shape, including the electrical
component union, property ranges and endpoint syntax. Run the Rust-backed
validator for ID uniqueness, actual pin names and connectivity. It checks
meter topology after the underlying nodes and wires pass. For example,
changing the two-resistor example to `"across": ["R1"]` yields
`not_parallel` at `/nodes/4/props/across`. Move `V1.neg` to `R1.b` or
restore the second ID.

The shared envelope still uses `0.1-draft`. Earlier drafts allowed arbitrary
electrical strings. Migrate them by naming catalog types, moving quantities
to the listed properties, specifying pins and adding measurement paths.
Other domains retain their generic rules.

To add a component, define its pins, independent sections, properties and
any measurement leads in the [catalog](../crates/domains/src/electrical/catalog.rs).
Add a wiring test and [regenerate the contracts](../README.md#checks-and-contract-updates).
The generator updates the schema, this guide's reference table and, through
the desktop contracts command, the TypeScript types. Keep published names,
unit meanings and pin roles stable. A breaking change to this electrical
contract should introduce a new version with migration examples.
