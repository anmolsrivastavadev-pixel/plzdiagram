"""The importable API: validate, render, save, catalog and the Diagram builder."""

import json
import pickle
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

import plzdiagram
from plzdiagram import Diagram, DiagramError, Issue, catalog, render, save, validate

ROOT = Path(__file__).resolve().parents[1]
LOOP = ROOT / "examples/electrical/series-loop.json"
FLOWCHART = ROOT / "examples/flowchart/review-loop.json"
SIGNATURES = {"svg": b"<svg", "png": b"\x89PNG", "pdf": b"%PDF", "json": b"{"}


def loop():
    d = Diagram("electrical")
    d.add("B", "battery", voltage_v=9)
    d.add("R", "resistor", label="Load", resistance_ohm=470)
    d.connect("B.positive", "R.a")
    d.connect("R.b", "B.negative")
    return d


def open_loop():
    d = loop()
    d.disconnect("R.b", "B.negative")
    return d


def shorted_battery():
    d = loop()
    d.connect("B.positive", "B.negative")
    return d


def shorted_part():
    d = loop()
    d.add("S", "resistor")
    d.connect("S.a", "R.a")
    d.connect("S.b", "R.a")
    return d


def no_battery():
    d = Diagram()
    d.add("R", "resistor")
    return d


def repeated_wire():
    d = loop()
    d.connect("B.positive", "R.a")
    return d


def separate_loop():
    d = loop()
    d.add("C", "battery")
    d.add("S", "resistor")
    d.connect("C.positive", "S.a")
    d.connect("S.b", "C.negative")
    return d


UNDRAWABLE = [
    open_loop,
    shorted_battery,
    shorted_part,
    no_battery,
    repeated_wire,
    separate_loop,
]


def test_public_names_are_importable():
    assert set(plzdiagram.__all__) <= set(dir(plzdiagram))
    for name in plzdiagram.__all__:
        assert getattr(plzdiagram, name).__module__ == "plzdiagram"
    with pytest.raises(AttributeError, match="missing"):
        _ = plzdiagram.missing
    assert (Path(plzdiagram.__file__).parent / "py.typed").exists()
    assert (Path(plzdiagram.__file__).parent / "_native.pyi").exists()


@pytest.mark.parametrize("path", [LOOP, FLOWCHART], ids=lambda p: p.stem)
@pytest.mark.parametrize("format", SIGNATURES)
def test_render_and_save_every_format_from_every_input(path, format, tmp_path):
    text = path.read_text(encoding="utf-8")
    drawing = render(text, format)
    assert drawing.startswith(SIGNATURES[format])
    for spec in (json.loads(text), Diagram.from_json(text)):
        assert validate(spec) == []
        assert render(spec, format) == drawing
        save(spec, tmp_path / f"out.{format}")
        assert (tmp_path / f"out.{format}").read_bytes() == drawing
    if format == "svg":
        assert render(text) == path.with_suffix(".svg").read_bytes()


def test_json_output_is_a_resolved_layout():
    schema = json.loads((ROOT / "schemas/layout.schema.json").read_text("utf-8"))
    Draft202012Validator(schema).validate(json.loads(loop().render("json")))


@pytest.mark.parametrize("build", UNDRAWABLE, ids=lambda f: f.__name__)
def test_validate_and_render_report_the_same_wiring_mistakes(build, tmp_path):
    diagram = build()
    issues = diagram.validate()
    assert issues and all(i.code and i.path and i.message and i.hint for i in issues)
    with pytest.raises(DiagramError) as caught:
        diagram.render()
    assert caught.value.issues == issues
    assert issues[0].path in str(caught.value) and issues[0].hint in str(caught.value)
    kept = tmp_path / "out.svg"
    kept.write_text("keep")
    with pytest.raises(DiagramError):
        diagram.save(kept)
    assert kept.read_text() == "keep"
    # Moving between processes keeps the issues.
    assert pickle.loads(pickle.dumps(caught.value)).issues == issues


@pytest.mark.parametrize(
    "path",
    [p for p in sorted((ROOT / "examples/broken").glob("*.json")) if "." not in p.stem],
    ids=lambda p: p.stem,
)
def test_broken_examples_raise_the_recorded_issues(path):
    recorded = json.loads(path.with_suffix(".issues.json").read_text("utf-8"))
    with pytest.raises(DiagramError) as caught:
        render(path.read_text(encoding="utf-8"))
    assert caught.value.issues == [Issue(**fields) for fields in recorded]


def test_nominal_findings_do_not_stop_a_drawing():
    spec = json.loads((ROOT / "examples/electrical/meters.json").read_text("utf-8"))
    spec["nodes"][1]["props"]["reading_a"] = 0
    assert [issue.code for issue in validate(spec)] == ["incorrect_reading"]
    assert render(spec).startswith(b"<svg")


def test_wrong_input_is_not_a_diagram_error(tmp_path):
    for call in (validate, render, Diagram.from_json):
        with pytest.raises(ValueError, match="line 1") as caught:
            call('{"domain":')
        assert not isinstance(caught.value, DiagramError)
    for call in (validate, render):
        with pytest.raises(TypeError, match="Diagram.load"):
            call(LOOP)
    with pytest.raises(ValueError, match="unsupported format 'gif'"):
        render(loop(), "gif")
    with pytest.raises(ValueError, match="unsupported format 'gif'"):
        save(loop(), tmp_path / "out.gif")
    with pytest.raises(ValueError, match="extension"):
        save(loop(), tmp_path / "out")
    assert not list(tmp_path.iterdir())


def test_save_never_overwrites_the_loaded_file(tmp_path, monkeypatch):
    source = tmp_path / "circuit.json"
    source.write_bytes(LOOP.read_bytes())
    monkeypatch.chdir(tmp_path)
    diagram = Diagram.load("circuit.json")
    (tmp_path / "elsewhere").mkdir()
    monkeypatch.chdir(tmp_path / "elsewhere")
    for path in (source, "../circuit.json"):
        with pytest.raises(ValueError, match="different from the input"):
            diagram.save(path)
    assert source.read_bytes() == LOOP.read_bytes()
    diagram.save(str(tmp_path / "circuit.layout.json"))
    source.unlink()
    diagram.save(source)
    assert "geometry" in json.loads(source.read_text(encoding="utf-8"))


def test_catalog_matches_the_command(plz):
    parts = catalog()
    assert parts == json.loads(plz("catalog", "--json"))
    assert {part["domain"] for part in parts} == {"electrical", "flowchart", "math"}
    (led,) = [part for part in catalog("electrical") if part["kind"] == "led"]
    assert led["ports"] == ["anode", "cathode"] and "color" in led["properties"]
    assert catalog("missing") == []


def test_builder_edits_and_conversion():
    d = loop()
    d.edit("R", label="Limiter", resistance_ohm=None, power_w=0.5)
    d.rename("R", "R1")
    spec = d.to_dict()
    assert spec["nodes"][1] == {
        "id": "R1",
        "type": "resistor",
        "label": "Limiter",
        "props": {"power_w": 0.5},
    }
    assert spec["edges"][0] == {"from": "B.positive", "to": "R1.a"}
    assert json.loads(d.to_json(indent=2)) == spec
    for copy in (Diagram.from_dict(spec), Diagram.from_json(d.to_json())):
        assert copy.to_dict() == spec
        copy.remove("R1")
        assert copy.to_dict()["edges"] == []
    spec["nodes"].clear()
    assert len(d.to_dict()["nodes"]) == 2


def test_builder_does_not_share_lists_with_the_caller():
    across = ["R"]
    d = loop()
    d.add("V", "voltmeter", across=across)
    across.append("B")
    assert d.to_dict()["nodes"][2]["props"] == {"across": ["R"]}


def test_failed_edits_leave_the_diagram_unchanged():
    d = Diagram("flowchart", title="Review")
    d.add("check", "decision")
    d.add("done", "end")
    d.connect("check", "done", label="yes")
    d.connect("check", "done", label="no")
    before = d.to_dict()
    with pytest.raises(ValueError, match='Pass label= to pick one.*label="yes"'):
        d.disconnect("check", "done")
    with pytest.raises(ValueError, match="has no property 'b'"):
        d.edit("check", a=1, b=None)
    with pytest.raises(ValueError, match="unknown node 'x'"):
        d.remove("x")
    with pytest.raises(ValueError, match="already exists"):
        d.rename("check", "done")
    assert d.to_dict() == before
    d.disconnect("check", "done", label="no")
    assert len(d.to_dict()["edges"]) == 1


@pytest.mark.parametrize(
    "text",
    [
        "[]",
        '["0.1-draft","electrical",null,[]]',
        '{"domain":"math","nodes":[["A","point",null,{}]]}',
    ],
)
def test_from_json_needs_objects(text):
    with pytest.raises(ValueError):
        Diagram.from_json(text)


def test_command_reports_wiring_but_still_saves_unfinished_circuits(plz):
    data = open_loop().to_json().encode()
    issues = json.loads(plz("validate", "-", data=data, status=1))
    assert [Issue(**issue) for issue in issues] == open_loop().validate()
    plz("new", "draft", "--from", "-", data=data)
    plz("connect", "R.b", "B.negative")
    assert json.loads(plz("validate")) == []


def test_guide_examples_run(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    guide = (ROOT / "docs/python.md").read_text(encoding="utf-8")
    blocks = [part.split("```")[0] for part in guide.split("```python\n")[1:]]
    assert len(blocks) >= 3
    names = {}
    for block in blocks:
        exec(block, names)  # noqa: S102
    assert {"lamp.svg", "review.pdf"} <= {path.name for path in tmp_path.iterdir()}
