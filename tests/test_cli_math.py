import json
from pathlib import Path

TRIANGLE = Path(__file__).resolve().parents[1] / "examples/math/triangle.json"


def test_example_renders_in_every_format(plz):
    assert json.loads(plz("validate", TRIANGLE)) == []
    assert plz(TRIANGLE) == TRIANGLE.with_suffix(".svg").read_bytes()
    data = TRIANGLE.read_bytes()
    assert plz("render", "-", "--format", "png", data=data).startswith(b"\x89PNG")
    assert plz("render", "-", "--format", "pdf", data=data).startswith(b"%PDF-")
    layout = json.loads(plz("render", "-", "--format", "json", data=data))
    nodes = layout["geometry"]["scene"]["nodes"]
    assert {name: node["min"] for name, node in nodes.items()} == {
        "A": [-80, 120],
        "B": [160, 120],
        "C": [160, -200],
    }


def test_invalid_input_reports_where_and_how_to_fix_it(plz):
    spec = json.loads(TRIANGLE.read_bytes())
    spec["nodes"][0]["props"]["x"] = "-2"
    del spec["nodes"][1]["props"]["y"]
    spec["edges"][2]["to"] = "A"
    data = json.dumps(spec).encode()
    issues = json.loads(plz("validate", "-", data=data, status=1))
    assert [(issue["code"], issue["path"]) for issue in issues] == [
        ("invalid_property", "/nodes/0/props/x"),
        ("missing_property", "/nodes/1/props/y"),
        ("degenerate_segment", "/edges/2/to"),
    ]
    assert all(issue["message"] and issue["hint"] for issue in issues)
    assert json.loads(plz("-", data=data, status=1)) == issues


def test_build_a_plane_one_edit_at_a_time(plz):
    plz("new", "plane", "--domain", "math")
    plz("add", "A", "point", "--props", '{"x":0,"y":0}')
    plz("add", "B", "point", "--props", '{"x":3,"y":4}')
    plz("connect", "A", "B", "--label", "5")
    before = plz("show")
    (issue,) = json.loads(plz("add", "C", "point", "--props", '{"x":1}', status=1))
    assert (issue["code"], issue["path"]) == ("missing_property", "/nodes/2/props/y")
    assert plz("show") == before
    assert b">5</text>" in plz("render")
