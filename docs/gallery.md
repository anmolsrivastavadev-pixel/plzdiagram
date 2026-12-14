# Circuit gallery

Compare the wiring in each diagram, then expand its JSON to see how the parts connect.

## Limiting LED current

The 470 Ω resistor limits the current through the red LED on a 9 V supply.

![LED with a current-limiting resistor](gallery/led_resistor.svg)

[Open SVG](gallery/led_resistor.svg) · [Open JSON](../examples/demo/led_resistor.json)

<details>
<summary>Show circuit JSON</summary>

```json
{
  "domain": "electrical",
  "title": "LED with a current-limiting resistor",
  "nodes": [
    {"id": "B1", "type": "battery",  "label": "9 V",   "props": {"voltage_v": 9}},
    {"id": "R1", "type": "resistor", "label": "470 Ω", "props": {"resistance_ohm": 470}},
    {"id": "D1", "type": "led",      "label": "Red",   "props": {"color": "red"}}
  ],
  "edges": [
    {"from": "B1.positive", "to": "R1.a"},
    {"from": "R1.b", "to": "D1.anode"},
    {"from": "D1.cathode", "to": "B1.negative"}
  ]
}
```

</details>

## Two bulbs in series

The same current flows through both identical bulbs, which share the 6 V supply equally.

![Two identical lamps in series](gallery/series_bulbs.svg)

[Open SVG](gallery/series_bulbs.svg) · [Open JSON](../examples/demo/series_bulbs.json)

<details>
<summary>Show circuit JSON</summary>

```json
{
  "domain": "electrical",
  "title": "Two identical lamps in series",
  "nodes": [
    {"id": "B1", "type": "battery", "label": "6 V", "props": {"voltage_v": 6}},
    {"id": "L1", "type": "lamp", "label": "3 V", "props": {"voltage_v": 3}},
    {"id": "L2", "type": "lamp", "label": "3 V", "props": {"voltage_v": 3}}
  ],
  "edges": [
    {"from": "B1.positive", "to": "L1.a"},
    {"from": "L1.b", "to": "L2.a"},
    {"from": "L2.b", "to": "B1.negative"}
  ]
}
```

</details>

## Two bulbs in parallel

Each branch connects directly across the supply, so each bulb gets the full 6 V.

![Two lamps across the same supply](gallery/parallel_bulbs.svg)

[Open SVG](gallery/parallel_bulbs.svg) · [Open JSON](../examples/demo/parallel_bulbs.json)

<details>
<summary>Show circuit JSON</summary>

```json
{
  "domain": "electrical",
  "title": "Two lamps across the same supply",
  "nodes": [
    {"id": "B1", "type": "battery", "label": "6 V", "props": {"voltage_v": 6}},
    {"id": "L1", "type": "lamp", "label": "6 V", "props": {"voltage_v": 6}},
    {"id": "L2", "type": "lamp", "label": "6 V", "props": {"voltage_v": 6}}
  ],
  "edges": [
    {"from": "B1.positive", "to": "L1.a"},
    {"from": "L1.b", "to": "B1.negative"},
    {"from": "B1.positive", "to": "L2.a"},
    {"from": "L2.b", "to": "B1.negative"}
  ]
}
```

</details>

## Measuring current and voltage

The ammeter sits in series with the load and the voltmeter measures the potential difference across R1.

![Current through the loop and voltage across one resistor](gallery/meters.svg)

[Open SVG](gallery/meters.svg) · [Open JSON](../examples/demo/meters.json)

<details>
<summary>Show circuit JSON</summary>

```json
{
  "version": "0.1-draft",
  "domain": "electrical",
  "title": "Current through the loop and voltage across one resistor",
  "nodes": [
    {"id": "B1", "type": "battery", "props": {"voltage_v": 9, "cells": 6}},
    {"id": "A1", "type": "ammeter", "props": {"mode": "dc", "range_a": 0.1}},
    {"id": "R1", "type": "resistor", "label": "100 Ω", "props": {"resistance_ohm": 100}},
    {"id": "V1", "type": "voltmeter", "props": {"across": ["R1"], "range_v": 10}}
  ],
  "edges": [
    {"from": "B1.positive", "to": "A1.positive"},
    {"from": "A1.negative", "to": "R1.a"},
    {"from": "R1.b", "to": "B1.negative"},
    {"from": "V1.positive", "to": "R1.a"},
    {"from": "V1.negative", "to": "R1.b"}
  ]
}
```

</details>

## Charging a capacitor

Closing S1 charges the 100 µF capacitor through the 10 kΩ resistor with a time constant of one second.

![Charging a capacitor through a resistor](gallery/switch_capacitor.svg)

[Open SVG](gallery/switch_capacitor.svg) · [Open JSON](../examples/demo/switch_capacitor.json)

<details>
<summary>Show circuit JSON</summary>

```json
{
  "domain": "electrical",
  "title": "Charging a capacitor through a resistor",
  "nodes": [
    {"id": "B1", "type": "battery", "props": {"voltage_v": 5}},
    {"id": "S1", "type": "switch", "props": {"state": "closed"}},
    {"id": "R1", "type": "resistor", "props": {"resistance_ohm": 10000}},
    {"id": "C1", "type": "capacitor", "props": {"capacitance_f": 0.0001}}
  ],
  "edges": [
    {"from": "B1.positive", "to": "S1.a"},
    {"from": "S1.b", "to": "R1.a"},
    {"from": "R1.b", "to": "C1.a"},
    {"from": "C1.b", "to": "B1.negative"}
  ]
}
```

</details>

Rebuild this page from the repository root with `python3 scripts/demo_gallery.py`.
