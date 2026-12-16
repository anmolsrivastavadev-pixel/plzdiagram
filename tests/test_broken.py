"""The five broken classroom circuits: each must fail with the recorded issues,
and applying the repair its hint describes must give a circuit that renders.

Regenerate the recorded issues with UPDATE_GOLDEN=1 and review the diff."""

import json
import os
import subprocess
from dataclasses import asdict
from pathlib import Path

import pytest

from plzdiagram import validate

ROOT = Path(__file__).resolve().parents[1]
BROKEN = ROOT / "examples/broken"

# What an agent changes after reading each hint, as (JSON Pointer, new value).
# A pointer ending in "/-" appends to a list; REMOVE deletes the item.
REMOVE = object()
REPAIRS = {
    "led_resistor": [("/edges/1/to", "D1.anode")],
    "series_bulbs": [
        (
            "/nodes/-",
            {"id": "L2", "type": "lamp", "label": "3 V", "props": {"voltage_v": 3}},
        )
    ],
    "parallel_bulbs": [
        ("/nodes/2/id", "L2"),
        ("/edges/2/to", "L2.a"),
        ("/edges/3/from", "L2.b"),
    ],
    "meters": [
        ("/edges/0/to", "A1.positive"),
        ("/edges/3/to", "R1.a"),
        ("/edges/2", REMOVE),
    ],
    "switch_capacitor": [("/nodes/3/type", "capacitor")],
}


def apply(spec, repairs):
    for pointer, value in repairs:
        *parents, last = pointer.lstrip("/").split("/")
        target = spec
        for key in parents:
            target = target[int(key) if isinstance(target, list) else key]
        if last == "-":
            target.append(value)
        elif value is REMOVE:
            del target[int(last)]
        elif isinstance(target, list):
            target[int(last)] = value
        else:
            target[last] = value
    return spec


def test_every_broken_circuit_has_a_repair():
    assert sorted(p.stem for p in BROKEN.glob("*.json") if "." not in p.stem) == sorted(
        REPAIRS
    )


@pytest.mark.parametrize("name", sorted(REPAIRS))
def test_validator_reports_the_recorded_issues(name):
    issues = [
        asdict(issue) for issue in validate((BROKEN / f"{name}.json").read_text())
    ]
    golden = BROKEN / f"{name}.issues.json"
    if os.environ.get("UPDATE_GOLDEN"):
        golden.write_text(json.dumps(issues, indent=2, ensure_ascii=False) + "\n")
    assert issues, "a broken circuit must report at least one issue"
    assert issues == json.loads(golden.read_text(encoding="utf-8"))


@pytest.mark.parametrize("name", sorted(REPAIRS))
def test_hinted_repair_renders(name, tmp_path):
    spec = apply(json.loads((BROKEN / f"{name}.json").read_text()), REPAIRS[name])
    text = json.dumps(spec)
    assert validate(text) == []
    out = tmp_path / "out.svg"
    subprocess.run(
        ["plz", "render", "-", "-o", str(out)], input=text, text=True, check=True
    )
    assert out.read_text(encoding="utf-8").lstrip().startswith("<svg")
