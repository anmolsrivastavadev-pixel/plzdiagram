import json
import pickle
import sqlite3
import subprocess
import sys
from contextlib import closing
from pathlib import Path

import pytest

import plzdiagram

EXAMPLES = Path(__file__).resolve().parents[1] / "examples"
LOOP = EXAMPLES / "electrical/series-loop.json"
FLOWCHART = EXAMPLES / "flowchart/review-loop.json"

NEW = ["new", "lamp"]
BATTERY = ["add", "B", "battery", "--props", '{"voltage_v":9}']
RESISTOR = ["add", "R", "resistor"]


def run_plz(cwd, *args, data=None):
    return subprocess.run(
        ["plz", *args], cwd=cwd, input=data, capture_output=True, check=False
    )


@pytest.fixture
def batch(tmp_path):
    def run(*lines, data=None):
        text = [line if isinstance(line, str) else json.dumps(line) for line in lines]
        file = tmp_path / "commands.jsonl"
        file.write_text("\n".join(text) + "\n", encoding="utf-8")
        return run_plz(tmp_path, "batch", file, data=data)

    return run


def saved(cwd):
    with closing(sqlite3.connect(cwd / ".plz/diagrams.db")) as db:
        return [
            db.execute(f"SELECT * FROM {table} ORDER BY 1, 2, 3").fetchall()
            for table in ("diagrams", "history")
        ]


def test_batch_matches_separate_commands(batch, tmp_path):
    commands = [
        ["catalog", "resistor"],
        NEW,
        [*BATTERY, "--label", "9 V Ω"],
        RESISTOR,
        ["show"],
        ["connect", "B.positive", "R.a"],
        ["connect", "R.b", "B.negative"],
        ["edit", "R", "--props", '{"resistance_ohm":470}'],
        ["undo"],
        ["undo"],
        ["redo"],
        ["show", "--help"],
        ["validate"],
        ["render", "--format", "png"],
        ["catalog", "led", "--json"],
        ["new", "review", "--from", str(FLOWCHART)],
        ["-d", "lamp", "rename", "R", "load"],
        ["list"],
        [str(LOOP)],
        ["prompt", "flowchart: Draft -> Publish", "-o", "flow.pdf"],
        ["render", "-o", "review.svg"],
    ]
    separate = tmp_path / "separate"
    separate.mkdir()
    expected = b""
    for command in commands:
        result = run_plz(separate, *command)
        assert result.returncode == 0, result.stderr
        expected += result.stdout

    result = batch(*commands)
    assert (result.returncode, result.stderr) == (0, b"")
    assert result.stdout == expected
    assert saved(tmp_path) == saved(separate)
    for name in ("flow.pdf", "review.svg"):
        assert (tmp_path / name).read_bytes() == (separate / name).read_bytes()


@pytest.mark.parametrize(
    ("bad", "status", "error"),
    [
        (["add", "B", "battery"], 1, ""),
        (["remove", "missing"], 2, "unknown node 'missing'"),
        (["add", "X"], 2, "arguments are required: type"),
        (["-d", "lamp", "list"], 2, "--diagram needs"),
        (["batch", "commands.jsonl"], 2, "cannot run another batch"),
        ('["add","X"', 2, "invalid JSON at column 11"),
        ({"command": "list"}, 2, "JSON array of strings"),
        ([], 2, "JSON array of strings"),
        (["add", "X", "battery", "--props", {"voltage_v": 9}], 2, "Quote numbers"),
    ],
)
def test_batch_stops_at_the_failed_line(batch, tmp_path, bad, status, error):
    result = batch(NEW, "", BATTERY, bad, RESISTOR)
    stderr = result.stderr.decode()
    assert result.returncode == status
    assert error in stderr
    assert "batch stopped at line 4." in stderr.splitlines()[-1]
    if status == 1:
        assert json.loads(result.stdout)[0]["code"] == "duplicate_id"
    else:
        assert result.stdout == b""

    # The battery stays saved as one undo step and the resistor never ran.
    assert len(saved(tmp_path)[1]) == 1
    result = batch(["show"], ["undo"], ["show"])
    before, after = result.stdout.splitlines()
    assert [node["id"] for node in json.loads(before)["nodes"]] == ["B"]
    assert json.loads(after)["nodes"] == []


def test_batch_leaves_stdin_for_a_spec(batch, tmp_path):
    result = batch(["new", "loop", "--from", "-"], ["render"], data=LOOP.read_bytes())
    assert result.returncode == 0, result.stderr
    assert result.stdout == LOOP.with_suffix(".svg").read_bytes()

    for file, error in (("-", b"batch needs a file"), ("missing", b"missing")):
        result = run_plz(tmp_path, "batch", file)
        assert result.returncode == 2 and not result.stdout
        assert error in result.stderr and b"line" not in result.stderr


def test_library_api_loads_on_first_use():
    script = (
        "import sys, plzdiagram.cli\n"
        "assert 'plzdiagram._api' not in sys.modules\n"
        "from plzdiagram import *\n"
        'assert validate(\'{"domain":"electrical","nodes":[]}\') == []\n'
    )
    subprocess.run([sys.executable, "-c", script], check=True)
    assert {"Issue", "validate"} <= set(dir(plzdiagram))
    issue = plzdiagram.Issue("code", "/path", "message")
    assert repr(type(issue)) == "<class 'plzdiagram.Issue'>"
    assert pickle.loads(pickle.dumps(issue)) == issue
    assert not hasattr(plzdiagram, "missing")
