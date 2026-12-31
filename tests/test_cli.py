import json
import os
import subprocess
from pathlib import Path

import pytest

EXAMPLES = Path(__file__).resolve().parents[1] / "examples"
LOOP = EXAMPLES / "electrical/series-loop.json"
FLOWCHART = EXAMPLES / "flowchart/review-loop.json"


def test_switch_and_edit(plz):
    plz("new", "loop", "--domain", "electrical")
    plz("add", "B", "battery", "--props", '{"voltage_v":9}')
    plz("new", "other")
    plz("--diagram", "loop", "add", "R", "resistor", "--label", "470 Ω")
    assert json.loads(plz("show"))["nodes"] == []
    assert plz("list").splitlines() == [b"  loop", b"* other"]
    plz("use", "loop")
    plz("connect", "B.positive", "R.a")
    plz("connect", "R.b", "B.negative")
    nodes = json.loads(plz("show"))["nodes"]
    assert nodes[0]["props"] == {"voltage_v": 9}
    assert nodes[1]["label"] == "470 Ω"
    assert json.loads(plz("validate")) == []
    assert b"<svg" in plz("render")


def test_meters_can_be_wired_one_lead_at_a_time(plz):
    plz("new", "meters")
    plz("add", "B", "battery")
    plz("add", "R", "resistor")
    plz("add", "A", "ammeter")
    plz("add", "V", "voltmeter", "--props", '{"across":["R"]}')
    plz("connect", "B.positive", "A.positive")
    for command in ("validate", "render"):
        issues = json.loads(plz(command, status=1))
        assert [i["code"] for i in issues] == ["unconnected_meter"] * 2
    before = plz("show")
    (issue,) = json.loads(plz("connect", "A.negative", "B.negative", status=1))
    assert issue["code"] == "not_in_series"
    assert plz("show") == before
    plz("connect", "A.negative", "R.a")
    plz("connect", "R.b", "B.negative")
    plz("connect", "V.positive", "R.a")
    plz("connect", "V.negative", "R.b")
    assert json.loads(plz("validate")) == []
    assert plz("render").startswith(b"<svg")


def test_failed_edits_preserve_selection_and_spec(plz):
    plz("show", status=2)
    plz("new", "loop", "--from", LOOP)
    before = plz("show")
    plz("use", "missing", status=2)
    plz("new", "loop", status=2)
    plz("new", "invalid", "--from", "[]", status=2)
    plz("add", "X", "resistor", "--props", "{", status=2)
    (issue,) = json.loads(plz("connect", "R1.bad", "B1.negative", status=1))
    assert issue["code"] == "unknown_port" and issue["path"] == "/edges/3/from"
    assert issue["hint"]
    (issue,) = json.loads(plz("add", "B1", "battery", status=1))
    assert issue["code"] == "duplicate_id"
    assert plz("show") == before


def test_agent_render(plz, tmp_path):
    expected = LOOP.with_suffix(".svg").read_bytes()
    assert plz(LOOP) == expected
    assert plz(LOOP.read_text(encoding="utf-8")) == expected
    assert plz("-", data=LOOP.read_bytes()) == expected
    spec = json.loads(LOOP.read_bytes())
    spec["title"] = "x" * 200_000
    payload = json.dumps(spec).encode()
    plz("render", "-", "-o", "circuit.svg", data=payload)
    assert (tmp_path / "circuit.svg").read_bytes() == expected
    assert json.loads(plz("validate", "-", data=payload)) == []
    assert not (tmp_path / ".plz").exists()


def test_flowchart_render(plz, tmp_path):
    expected = FLOWCHART.with_suffix(".svg").read_bytes()
    assert plz(FLOWCHART) == expected
    assert json.loads(plz("validate", str(FLOWCHART))) == []
    plz("render", str(FLOWCHART), "-o", "review.svg")
    assert (tmp_path / "review.svg").read_bytes() == expected

    spec = json.loads(FLOWCHART.read_bytes())
    spec["edges"][3]["label"] = "yes"
    (issue,) = json.loads(
        plz("validate", "-", data=json.dumps(spec).encode(), status=1)
    )
    assert (
        issue["code"] == "duplicate_branch_label" and issue["path"] == "/edges/3/label"
    )


def test_flowchart_edit_rejects_duplicate_branch_without_changing_source(plz):
    plz("new", "review", "--domain", "flowchart")
    plz("add", "check", "decision", "--label", "Ready?")
    plz("add", "done", "end")
    plz("connect", "check", "done", "--label", "yes")
    before = plz("show")
    (issue,) = json.loads(
        plz("connect", "check", "check", "--label", " yes ", status=1)
    )
    assert (issue["code"], issue["path"]) == (
        "duplicate_branch_label",
        "/edges/1/label",
    )
    assert plz("show") == before
    plz("connect", "check", "check", "--label", "no")
    assert plz("render") == plz("-", data=plz("show"))


@pytest.mark.parametrize("example", [LOOP, FLOWCHART])
def test_export_formats(plz, tmp_path, example):
    assert plz(example, "-o", "diagram.PNG") == b""
    png = (tmp_path / "diagram.PNG").read_bytes()
    assert png.startswith(b"\x89PNG\r\n\x1a\n") and png.endswith(b"IEND\xaeB`\x82")
    pdf = plz("render", "-", "--format", "pdf", data=example.read_bytes())
    assert pdf.startswith(b"%PDF-") and pdf.rstrip().endswith(b"%%EOF")
    assert plz(example, "-o", "diagram.layout.json") == b""
    layout = json.loads((tmp_path / "diagram.layout.json").read_bytes())
    spec = json.loads(example.read_bytes())
    assert layout["spec"]["domain"] == spec["domain"]
    assert set(layout["geometry"]["scene"]["nodes"]) == {
        node["id"] for node in spec["nodes"]
    }
    assert len(layout["geometry"]["scene"]["routes"]) == len(spec["edges"])
    assert not (tmp_path / ".plz").exists()


def test_named_exports_and_explicit_format(plz, tmp_path):
    plz("new", "circuit", "--from", LOOP)
    plz("new", "chart", "--from", FLOWCHART)
    plz("render", "-o", "active.pdf")
    assert (tmp_path / "active.pdf").read_bytes().startswith(b"%PDF-")
    layout = json.loads(plz("-d", "circuit", "render", "--format", "json"))
    assert layout["spec"]["domain"] == "electrical"
    plz("render", "-o", "image.bin", "--format", "svg")
    assert (tmp_path / "image.bin").read_bytes() == FLOWCHART.with_suffix(
        ".svg"
    ).read_bytes()
    assert json.loads(plz("show"))["domain"] == "flowchart"


def test_export_errors_leave_existing_output_intact(plz, tmp_path):
    target = tmp_path / "existing.png"
    target.write_bytes(b"previous")
    plz(LOOP, "--format", "invalid", "-o", target, status=2)
    plz(LOOP, "-o", "unknown.foo", status=2)
    assert not (tmp_path / "unknown.foo").exists()
    (issue,) = json.loads(plz(EXAMPLES / "hello.json", "-o", target, status=1))
    assert (issue["code"], issue["path"]) == ("unsupported_domain", "/domain")
    spec = json.loads(FLOWCHART.read_bytes())
    spec["nodes"][0]["label"] = "invalid\x01label"
    (issue,) = json.loads(
        plz("-", "-o", target, data=json.dumps(spec).encode(), status=1)
    )
    assert issue["path"] == "/nodes/0/label"
    assert target.read_bytes() == b"previous"


def test_bad_input_preserves_files(plz, tmp_path):
    source = tmp_path / "source.json"
    source.write_bytes(LOOP.read_bytes())
    plz(source, "-o", source, status=2)
    plz("render", "-", "-o", source, data=b"{", status=2)
    (issue,) = json.loads(plz(EXAMPLES / "hello.json", "-o", source, status=1))
    assert issue["code"] == "unsupported_domain" and issue["path"] == "/domain"
    assert source.read_bytes() == LOOP.read_bytes()


def test_render_protects_workspace_and_aliases(plz, tmp_path):
    plz("new", "loop", "--from", LOOP)
    before = plz("show")
    db = tmp_path / ".plz/diagrams.db"
    alias = tmp_path / "alias.svg"
    alias.hardlink_to(db)
    plz(LOOP, "--format", "pdf", "-o", db, status=2)
    plz("-", "-o", alias, data=LOOP.read_bytes(), status=2)
    assert plz("show") == before


def test_render_protects_redirected_input(tmp_path):
    source = tmp_path / "input.json"
    source.write_bytes(LOOP.read_bytes())
    with source.open("rb") as stream:
        result = subprocess.run(
            ["plz", "-", "-o", source], stdin=stream, capture_output=True, check=False
        )
    assert result.returncode == 2 and result.stderr
    assert source.read_bytes() == LOOP.read_bytes()


@pytest.mark.parametrize("suffix", ["svg", "png", "pdf", "layout.json"])
def test_render_preserves_read_only_output(plz, tmp_path, suffix):
    output = tmp_path / f"drawing.{suffix}"
    output.write_bytes(b"original")
    output.chmod(0o444)
    try:
        plz(LOOP, "-o", output, status=2)
        assert output.read_bytes() == b"original"
    finally:
        output.chmod(0o600)


@pytest.mark.skipif(os.name == "nt", reason="POSIX permissions and symbolic links")
def test_render_output_modes_and_links(plz, tmp_path):
    output = tmp_path / "drawing.svg"
    link = tmp_path / "link.svg"
    link.symlink_to(output)
    plz(LOOP, "-o", link, status=2)
    assert link.is_symlink() and not output.exists()
    mask = os.umask(0o027)
    try:
        plz(LOOP, "-o", output)
    finally:
        os.umask(mask)
    assert output.stat().st_mode & 0o777 == 0o640
    output.chmod(0o604)
    plz(LOOP, "-o", output)
    assert output.stat().st_mode & 0o777 == 0o604
    plz(LOOP, "-o", link, status=2)
    assert link.is_symlink()


def test_large_agent_graph(plz):
    nodes = [{"id": str(i), "type": "process"} for i in range(10_000)]
    edges = [{"from": str(i), "to": str(i + 1)} for i in range(len(nodes) - 1)]
    graph = {"domain": "flowchart", "nodes": nodes, "edges": edges}
    data = json.dumps(graph).encode()
    assert json.loads(plz("validate", "-", data=data)) == []
    plz("new", "big", "--from", "-", data=data)
    assert json.loads(plz("show")) == graph


def test_history_preserves_original_bytes_and_selection(plz):
    plz("new", "lamp", "--from", LOOP)
    seed = plz("show")
    plz("rename", "R1", "load")
    renamed = plz("show")
    plz("edit", "load", "--label", "Test")
    edited = plz("show")
    plz("new", "other")
    plz("add", "B", "battery")
    for action, expected in [
        ("undo", renamed),
        ("undo", seed),
        ("redo", renamed),
        ("redo", edited),
    ]:
        plz("-d", "lamp", action)
        assert plz("-d", "lamp", "show") == expected
        assert json.loads(plz("show"))["nodes"] == [{"id": "B", "type": "battery"}]
    plz("undo")
    assert json.loads(plz("show"))["nodes"] == []
    plz("undo", status=2)
    plz("use", "lamp")
    plz("redo", status=2)
    assert plz("show") == edited


def test_history_branches_only_after_real_changes(plz):
    plz("new", "chart", "--domain", "flowchart")
    plz("add", "a", "process", "--label", "A")
    plz("add", "b", "end")
    plz("connect", "a", "b")
    connected = plz("show")
    plz("undo")
    plz("connect", "a", "missing", status=1)
    plz("remove", "missing", status=2)
    plz("edit", "a", "--label", "A")
    plz("redo")
    assert plz("show") == connected
    plz("remove", "b")
    plz("undo")
    assert plz("show") == connected
    plz("disconnect", "a", "b")
    plz("redo", status=2)
    assert json.loads(plz("show"))["edges"] == []
    plz("undo")
    assert plz("show") == connected


def test_catalog_is_available_outside_a_workspace(plz, tmp_path):
    assert b"resistance_ohm" in plz("catalog", "resistor")
    (led,) = json.loads(plz("catalog", "led", "--json"))
    assert led["ports"] == ["anode", "cathode"]
    assert "red" in led["properties"]["color"]
    flow = json.loads(plz("catalog", "--domain", "flowchart", "--json"))
    assert {node["kind"] for node in flow} == {"start", "end", "process", "decision"}
    (point,) = json.loads(plz("catalog", "--domain", "math", "--json"))
    assert point["kind"] == "point" and set(point["properties"]) == {"x", "y"}
    plz("catalog", "missing", status=2)
    plz("-d", "example", "catalog", status=2)
    assert not (tmp_path / ".plz").exists()


def test_explicit_file_commands_skip_workspace_parser(monkeypatch, tmp_path, capfd):
    from plzdiagram import cli

    def unexpected_parser(prog):
        pytest.fail(f"{prog} built the workspace parser for a file command")

    monkeypatch.setattr(cli, "build_parser", unexpected_parser)
    assert cli.main(["validate", str(LOOP)]) == 0
    assert capfd.readouterr().out == "[]\n"
    dest = tmp_path / "out.svg"
    assert cli.main(["render", str(LOOP), "--output", str(dest)]) == 0
    assert dest.read_bytes() == LOOP.with_suffix(".svg").read_bytes()
    source = tmp_path / "source.json"
    source.write_bytes(LOOP.read_bytes())
    assert cli.main(["render", str(source), "-o", str(source)]) == 2
    assert "different from the input" in capfd.readouterr().err


@pytest.mark.parametrize("command", ["validate", "render"])
def test_explicit_help_still_uses_parser(plz, command):
    assert b"usage:" in plz(command, "--help").lower()
