"""English requests become specs offline, and unclear ones fail with a reason."""

import itertools
import json

import pytest


def summary(spec):
    return [(n["id"], n["type"], n["props"]) for n in spec["nodes"]]


def wires(spec):
    return [(e["from"], e["to"]) for e in spec["edges"]]


@pytest.mark.parametrize(
    "text",
    [
        "9V battery in series with a 470 ohm resistor and a red LED",
        "Draw a series circuit with a 9 V battery, a 470Ω resistor, and a red LED.",
        "please make me a series circuit: 9-volt battery, 0.47k resistor, red LED",
        "9V battery -> 470 ohm resistor -> red LED",
        "battery of 9V, current-limiting resistor (470 ohms) and LED (red) in series",
        "Can you connect a red LED to a 9V supply and a 470-ohm resistor in series?",
    ],
)
def test_series_phrasings(plz, text):
    spec = json.loads(plz("prompt", text))
    assert spec["domain"] == "electrical"
    assert sorted(summary(spec)) == [
        ("B1", "battery", {"voltage_v": 9}),
        ("D1", "led", {"color": "red"}),
        ("R1", "resistor", {"resistance_ohm": 470}),
    ]
    assert len(spec["edges"]) == 3


def test_series_wiring_follows_the_request(plz):
    spec = json.loads(
        plz("prompt", "two 1.5V batteries, an open switch and a 5 W bulb in series")
    )
    assert wires(spec) == [
        ("B1.positive", "B2.negative"),
        ("B2.positive", "S1.a"),
        ("S1.b", "L1.a"),
        ("L1.b", "B1.negative"),
    ]
    assert summary(spec)[2:] == [
        ("S1", "switch", {"state": "open"}),
        ("L1", "lamp", {"power_w": 5}),
    ]


@pytest.mark.parametrize(
    ("value", "part", "prop", "expected"),
    [
        ("4.7k", "resistor", "resistance_ohm", 4700),
        ("10 K ohm", "resistor", "resistance_ohm", 10_000),
        ("1 megohm", "resistor", "resistance_ohm", 1_000_000),
        ("1MΩ", "resistor", "resistance_ohm", 1_000_000),
        ("1mΩ", "resistor", "resistance_ohm", 0.001),
        ("100uF", "capacitor", "capacitance_f", 0.0001),
        ("22 µF", "capacitor", "capacitance_f", 0.000022),
        ("10 millihenry", "inductor", "inductance_h", 0.01),
        ("20 mA", "led", "current_a", 0.02),
    ],
)
def test_values_scale_exactly(plz, value, part, prop, expected):
    # The extra resistor limits the LED current, so every spec validates.
    text = f"9V battery, 330 ohm resistor and a {value} {part} in series"
    spec = json.loads(plz("prompt", text))
    assert spec["nodes"][2]["props"] == {prop: expected}


def test_parallel_circuits(plz):
    spec = json.loads(
        plz("prompt", "100 ohm and 220 ohm resistors in parallel with a 12V battery")
    )
    assert summary(spec) == [
        ("B1", "battery", {"voltage_v": 12}),
        ("R1", "resistor", {"resistance_ohm": 100}),
        ("R2", "resistor", {"resistance_ohm": 220}),
    ]
    assert wires(spec) == [
        ("B1.positive", "R1.a"),
        ("R1.b", "B1.negative"),
        ("B1.positive", "R2.a"),
        ("R2.b", "B1.negative"),
    ]
    mixed = "parallel circuit with a 9V battery, a 1k resistor and two lamps"
    assert len(json.loads(plz("prompt", mixed))["nodes"]) == 4


@pytest.mark.parametrize(
    "text",
    [
        (
            "9V battery with a red and a green LED in parallel, "
            "each with its own 470 ohm resistor"
        ),
        (
            "red and green LEDs, each in series with a 470 ohm resistor, "
            "in parallel with a 9V battery"
        ),
    ],
)
def test_each_adds_series_parts_to_every_branch(plz, text):
    spec = json.loads(plz("prompt", text))
    assert [n["id"] for n in spec["nodes"]] == ["B1", "D1", "R1", "D2", "R2"]
    assert [n["props"].get("color") for n in spec["nodes"]][1::2] == ["red", "green"]
    assert wires(spec)[3:] == [
        ("B1.positive", "D2.anode"),
        ("D2.cathode", "R2.a"),
        ("R2.b", "B1.negative"),
    ]


@pytest.mark.parametrize(
    ("text", "labels"),
    [
        ("Draft -> Review -> Publish", ["Draft", "Review", "Publish"]),
        ("Draft, review and publish.", ["Draft", "review", "publish"]),
        ("boil, then steep, and then pour", ["boil", "steep", "pour"]),
        ("mix then salt and stir then bake", ["mix", "salt and stir", "bake"]),
        (
            "Order, wash and dry, and pick and pack",
            ["Order", "wash and dry", "pick and pack"],
        ),
        ("Draft\nReview\n\nPublish", ["Draft", "Review", "Publish"]),
        ('Click "Save" → "Ready, or not?"', ['Click "Save"', "Ready, or not?"]),
        ("Prüfen; 出荷", ["Prüfen", "出荷"]),
    ],
)
def test_flowchart_steps(plz, text, labels):
    spec = json.loads(plz("prompt", f"Draw a flowchart: {text}"))
    assert spec["domain"] == "flowchart"
    assert [n["label"] for n in spec["nodes"]] == ["Start", *labels, "End"]
    kinds = [n["type"] for n in spec["nodes"]]
    assert kinds == ["start", *["process"] * len(labels), "end"]
    ids = [n["id"] for n in spec["nodes"]]
    assert wires(spec) == list(itertools.pairwise(ids))


def test_flowchart_title_count_and_named_ends(plz):
    text = "flow chart for making tea with three steps: Begin, steep, Done"
    spec = json.loads(plz("prompt", text))
    assert spec["title"] == "making tea"
    assert [(n["type"], n["label"]) for n in spec["nodes"]] == [
        ("start", "Begin"),
        ("process", "steep"),
        ("end", "Done"),
    ]


@pytest.mark.parametrize(
    ("text", "reason"),
    [
        ("", "empty"),
        ("a cat", "'cat'"),
        # Details that would otherwise vanish.
        ("9V battery in series with a lamp and a motor", "'motor'"),
        ("9V battery in series with two lamps, without a switch", "'without'"),
        ("9V battery in series with a lamp. Make it blue", "one sentence"),
        ("9V battery and a 5% resistor", "'%'"),
        ("9V battery in series with a 470 ohm", "ends before"),
        ("9V battery in series with", "ends with 'with'"),
        ("9V battery and a 470 ohm switch", "can't take"),
        # Values that could be read two ways.
        ("9V battery and a 1,000 ohm resistor", "comma"),
        ("9V battery and a 4k7 resistor", "'4k7'"),
        ("9V battery and a 100MF capacitor", "'100MF'"),
        ("-9V battery and a lamp", "Negative"),
        ("9V battery and 100 ohm, 2W resistor", "belongs to"),
        # Parts or wiring that could be read two ways.
        ("a lamp and a switch in series", "no battery"),
        ("9V battery", "only a battery"),
        ("battery, resistor and lamp", "in series"),
        ("9V battery in series with resistors", "how many"),
        ("a 9V battery and a lamp switch in series", "one part or two"),
        ("LED circuit with a 9V battery and 1k resistor", "extra part"),
        ("battery to lamp, lamp to switch in series", "already named"),
        ("9V battery -> lamp -> 9V battery", "already named"),
        ("9V battery, a switch and two lamps in parallel", "switch"),
        ("9V battery, a resistor and two lamps in parallel", "which parts"),
        ("9V battery in series with a switch and two lamps in parallel", "Mixed"),
        ("9V battery and two lamps in series, each with a resistor", "parallel"),
        ("1000 lamps in series with a 9V battery", "50"),
        ("flowchart", "steps"),
        ("flowchart of the login process", "steps"),
        ("flowchart from A to B", "steps"),
        ("circuit and flowchart: A, B", "first"),
        ("flowchart: A -> B, C", "mix"),
        ("flowchart: A, B and C and D", "more than one 'and'"),
        ("flowchart: A -> -> B", "no name"),
        ('flowchart: "A, B', "not closed"),
        ("flowchart with 4 steps: A, B, C", "4 steps but names 3"),
        ("flowchart: Draft -> Review -> Draft", "twice"),
        ("flowchart: Draft -> Ready? -> Publish", "decision"),
        ("flowchart: Draft, if ready publish, otherwise edit", "decision"),
        ("flowchart: Draft it. Make it blue", "sentence"),
        ("flowchart: A, End, B", "first or last"),
        ("x" * 4001, "4000"),
    ],
)
def test_unclear_requests_fail_with_a_reason(plz, text, reason):
    assert reason in plz("prompt", text, status=2)


def test_render_and_store(plz, tmp_path):
    text = "9V battery in series with a 470 ohm resistor and a red LED"
    plz("prompt", text, "-o", "loop.svg")
    assert (tmp_path / "loop.svg").read_bytes().startswith(b"<svg")
    assert not (tmp_path / ".plz").exists()
    plz("new", "loop", "--prompt", text)
    assert json.loads(plz("show")) == json.loads(plz("prompt", text))
    plz("new", "bad", "--prompt", "a cat", status=2)
    assert plz("list").splitlines() == [b"* loop"]


def test_circuit_rules_still_apply(plz):
    (issue,) = json.loads(plz("prompt", "9V battery and an LED", status=1))
    assert issue["code"] == "missing_current_limit"


def test_rejected_prompt_preserves_output_and_workspace(plz, tmp_path):
    output = tmp_path / "old.svg"
    output.write_bytes(b"previous")
    text = "9V battery and an LED"
    issues = plz("prompt", text, status=1)
    assert plz("prompt", text, "-o", output, status=1) == issues
    assert output.read_bytes() == b"previous"
    assert not (tmp_path / ".plz").exists()
    plz("new", "original")
    assert plz("new", "bad", "--prompt", text, status=1) == issues
    assert plz("list").splitlines() == [b"* original"]
