import json
import subprocess
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

from plzdiagram import validate

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples/electrical"
SCHEMA = Draft202012Validator(
    json.loads((ROOT / "schemas/spec.schema.json").read_text(encoding="utf-8"))
)


@pytest.mark.parametrize("path", sorted(EXAMPLES.glob("*.json")), ids=lambda p: p.stem)
def test_electrical_examples(path):
    text = path.read_text(encoding="utf-8")
    SCHEMA.validate(json.loads(text))
    assert validate(text) == []


@pytest.mark.parametrize(
    "kind,props,where",
    [
        ("resister", {}, "type"),
        ("battery", {"cells": 1.5}, "props/cells"),
        ("battery", {"cells": 0}, "props/cells"),
        ("lamp", {"power_w": True}, "props/power_w"),
        ("resistor", {"resistance_ohm": -1}, "props/resistance_ohm"),
        ("resistor", {"voltage_v": 5}, "props/voltage_v"),
        ("capacitor", {"capacitance_f": 0}, "props/capacitance_f"),
        ("potentiometer", {"position": 1.01}, "props/position"),
        ("switch", {"state": "on"}, "props/state"),
        ("ic", {"pins": ["a", "a"]}, "props/pins/1"),
        ("ic", {"pins": ["A.1"]}, "props/pins/0"),
        ("voltmeter", {}, "props/across"),
        ("voltmeter", {"across": []}, "props/across"),
        ("voltmeter", {"across": "R1"}, "props/across"),
        ("ohmmeter", {"across": [None]}, "props/across/0"),
    ],
)
def test_schema_and_native_reject_invalid_components(kind, props, where):
    spec = {
        "domain": "electrical",
        "nodes": [{"id": "X", "type": kind, "props": props}],
    }
    assert not SCHEMA.is_valid(spec)
    (issue,) = validate(json.dumps(spec))
    assert issue.path == f"/nodes/0/{where}"


def test_cli_reports_a_topology_error_for_a_well_formed_spec(tmp_path):
    spec = json.loads((EXAMPLES / "meters.json").read_text(encoding="utf-8"))
    spec["nodes"][4]["props"]["across"] = ["R1"]
    SCHEMA.validate(spec)
    path = tmp_path / "meter.json"
    path.write_text(json.dumps(spec), encoding="utf-8")
    result = subprocess.run(
        ["plzdiagram", "validate", str(path)],
        check=False,
        capture_output=True,
        text=True,
    )
    assert result.returncode == 1
    (issue,) = json.loads(result.stdout)
    assert issue["code"] == "not_parallel"
    assert issue["path"] == "/nodes/4/props/across"
    assert "V1.neg" in issue["message"]


def test_unknown_domains_keep_open_properties_and_optional_ports():
    spec = {
        "domain": "example",
        "nodes": [{"id": "R", "type": "resistor", "props": {"custom": True}}],
        "edges": [{"from": "R", "to": "R.anything"}],
    }
    SCHEMA.validate(spec)
    assert validate(json.dumps(spec)) == []


def test_every_component_accepts_its_documented_arguments():
    variants = SCHEMA.schema["$defs"]["ElectricalNode"]["oneOf"]
    for variant in variants:
        fields = variant["properties"]
        props = {}
        for name, rule in fields["props"]["properties"].items():
            if rule["type"] == "array":
                props[name] = ["R"]
            elif "enum" in rule:
                props[name] = rule["enum"][0]
            else:
                props[name] = 1
        for kind in fields["type"]["enum"]:
            nodes = [
                {"id": "X", "type": kind, "props": props},
                {"id": "R", "type": "resistor"},
                {"id": "B", "type": "battery"},
            ]
            edges = []
            if "across" in props:
                prefix = "v_" if kind == "wattmeter" else ""
                edges.extend(
                    [
                        {"from": f"X.{prefix}pos", "to": "R.a"},
                        {"from": f"X.{prefix}neg", "to": "R.b"},
                    ]
                )
            if kind in {"ammeter", "galvanometer", "wattmeter"}:
                prefix = "i_" if kind == "wattmeter" else ""
                edges.extend(
                    [
                        {"from": f"X.{prefix}pos", "to": "B.pos"},
                        {"from": f"X.{prefix}neg", "to": "R.a"},
                        {"from": "R.b", "to": "B.neg"},
                    ]
                )
            spec = {"domain": "electrical", "nodes": nodes, "edges": edges}
            SCHEMA.validate(spec)
            assert validate(json.dumps(spec)) == [], kind
