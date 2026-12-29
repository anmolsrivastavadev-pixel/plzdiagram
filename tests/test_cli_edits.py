import json
from pathlib import Path

import pytest

EXAMPLES = Path(__file__).resolve().parents[1] / "examples"
METERS = EXAMPLES / "electrical/meters.json"
FLOWCHART = EXAMPLES / "flowchart/review-loop.json"


def show(plz):
    return json.loads(plz("show"))


def node(plz, node_id):
    (found,) = [n for n in show(plz)["nodes"] if n["id"] == node_id]
    return found


def test_edit_merges_and_removes_properties(plz):
    plz("new", "meters", "--from", METERS)
    plz("edit", "B1", "--props", '{"cells":null,"voltage_v":6}', "--label", "6 Ω")
    assert node(plz, "B1") == {
        "id": "B1",
        "type": "battery",
        "props": {"voltage_v": 6},
        "label": "6 Ω",
    }
    plz("edit", "B1", "--props", '{"cells":4}')
    assert node(plz, "B1")["props"] == {"voltage_v": 6, "cells": 4}
    assert node(plz, "B1")["label"] == "6 Ω"


def test_edit_adds_properties_to_a_node_without_any(plz):
    plz("new", "loop")
    plz("add", "R", "resistor")
    plz("edit", "R", "--props", '{"resistance_ohm":10}')
    assert node(plz, "R")["props"] == {"resistance_ohm": 10}


def test_remove_drops_only_incident_edges(plz):
    plz("new", "review", "--from", FLOWCHART)
    plz("remove", "review")
    spec = show(plz)
    assert "review" not in [n["id"] for n in spec["nodes"]]
    assert spec["edges"] == [
        {"from": "start", "to": "draft"},
        {"from": "publish", "to": "end"},
    ]

    # Endpoints with pins count too, and R1 must not take R10 with it.
    plz("new", "pins")
    for name in ("R1", "R10", "R2"):
        plz("add", name, "resistor")
    plz("connect", "R1.b", "R2.a")
    plz("connect", "R2.b", "R1.a")
    plz("connect", "R10.a", "R2.a")
    plz("remove", "R1")
    assert show(plz)["edges"] == [{"from": "R10.a", "to": "R2.a"}]


def test_remove_keeps_a_measured_part(plz):
    plz("new", "meters", "--from", METERS)
    before = plz("show")
    issues = json.loads(plz("remove", "R2", status=1))
    assert issues[0]["code"] == "invalid_measurement_target"
    assert plz("show") == before
    plz("remove", "V1")
    plz("remove", "R2")


def test_rename_updates_pins_and_meters(plz):
    plz("new", "meters", "--from", METERS)
    plz("rename", "R1", "Rload")
    spec = show(plz)
    assert [e for e in spec["edges"] if "Rload" in e["from"] + e["to"]] == [
        {"from": "A1.negative", "to": "Rload.a"},
        {"from": "Rload.b", "to": "R2.a"},
        {"from": "V1.positive", "to": "Rload.a"},
    ]
    assert node(plz, "V1")["props"]["across"] == ["Rload", "R2"]
    assert json.loads(plz("validate")) == []
    plz("rename", "Rload", "R1")
    assert show(plz) == json.loads(METERS.read_bytes())


def test_rename_updates_whole_node_edges_but_not_text(plz):
    plz("new", "review", "--from", FLOWCHART)
    plz("rename", "review", "check")
    spec = show(plz)
    assert {"from": "check", "to": "publish", "label": "yes"} in spec["edges"]
    assert {"from": "revise", "to": "check"} in spec["edges"]
    assert node(plz, "check")["label"] == "Review passed?"


def test_disconnect_removes_one_direction(plz):
    plz("new", "review", "--from", FLOWCHART)
    plz("disconnect", "review", "revise")
    edges = show(plz)["edges"]
    assert len(edges) == 5
    assert {"from": "revise", "to": "review"} in edges

    plz("new", "meters", "--from", METERS)
    error = plz("disconnect", "R1.a", "A1.negative", status=2)
    assert "A1.negative R1.a" in error
    plz("disconnect", "A1.negative", "R1.a")
    assert {"from": "A1.negative", "to": "R1.a"} not in show(plz)["edges"]


def test_disconnect_picks_parallel_edges_by_label(plz):
    plz("new", "review", "--domain", "flowchart")
    plz("add", "check", "decision")
    plz("add", "done", "process")
    plz("connect", "check", "done", "--label", "yes")
    plz("connect", "check", "done", "--label", "no")
    plz("connect", "check", "done")
    error = plz("disconnect", "check", "done", status=2)
    assert '--label "yes"' in error and '--label "no"' in error
    plz("disconnect", "check", "done", "--label", "maybe", status=2)
    plz("disconnect", "check", "done", "--label", "")
    assert [e["label"] for e in show(plz)["edges"]] == ["yes", "no"]
    plz("disconnect", "check", "done", "--label", "yes")
    plz("disconnect", "check", "done")
    assert show(plz)["edges"] == []


@pytest.mark.parametrize(
    ("args", "expected"),
    [
        (("edit", "R1"), "--props"),
        (("edit", "missing", "--label", "x"), "B1, A1, R1"),
        (("edit", "R1", "--props", "[]"), "JSON object"),
        (("edit", "R1", "--props", "{"), "line 1"),
        (("edit", "R1", "--props", '{"nope":null}'), "resistance_ohm"),
        (("remove", "missing"), "unknown node"),
        (("rename", "missing", "R9"), "unknown node"),
        (("rename", "R1", "R2"), "already exists"),
        (("rename", "R1", "R.1"), "without '.'"),
        (("rename", "R1", " "), "nonempty"),
        (("disconnect", "R1.a", "R2.b"), "R1.b R2.a"),
    ],
)
def test_bad_edits_explain_and_change_nothing(plz, args, expected):
    plz("new", "meters", "--from", METERS)
    before = plz("show")
    assert expected in plz(*args, status=2)
    assert plz("show") == before


def test_rust_rejects_an_invalid_property(plz):
    plz("new", "meters", "--from", METERS)
    before = plz("show")
    issues = json.loads(plz("edit", "R1", "--props", '{"ohms":1}', status=1))
    assert issues[0]["path"].startswith("/nodes/2/props")
    assert plz("show") == before
