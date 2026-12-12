import json
import subprocess
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

from plzdiagram import validate

ROOT = Path(__file__).resolve().parents[1]
EXAMPLE = ROOT / "examples/hello.json"
CASES = ROOT / "tests/contracts"


def test_example_spec_is_valid():
    assert validate(EXAMPLE.read_text(encoding="utf-8")) == []


def test_validator_catches_unknown_node():
    issues = validate(
        json.dumps(
            {
                "domain": "example",
                "nodes": [{"id": "a", "type": "box"}],
                "edges": [{"from": "a", "to": "zzz"}],
            }
        )
    )
    assert len(issues) == 1 and "zzz" in issues[0].message


def test_shared_diagnostics():
    issues = validate((CASES / "issues.json").read_text(encoding="utf-8"))
    assert [(issue.code, issue.path) for issue in issues] == [
        ("duplicate_id", "/nodes/1/id"),
        ("unknown_node", "/edges/0/to"),
        ("unknown_node", "/edges/1/from"),
    ]


@pytest.mark.parametrize("bad", ["{", "{}", '{"domain":"x","nodes":[],"version":"v9"}'])
def test_bad_input(bad):
    with pytest.raises(ValueError):
        validate(bad)


@pytest.mark.parametrize(
    "path,status",
    [(EXAMPLE, 0), (CASES / "issues.json", 1), (CASES / "invalid.json", 2)],
)
def test_installed_command(path, status):
    result = subprocess.run(
        ["plzdiagram", "validate", str(path)],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == status
    if status == 2:
        assert result.stderr.startswith("plzdiagram:") and not result.stdout
    else:
        assert len(json.loads(result.stdout)) == (3 if status else 0)


@pytest.mark.parametrize(
    "schema,case,valid",
    [
        ("spec", EXAMPLE, True),
        ("spec", CASES / "issues.json", True),
        ("layout", CASES / "plane.json", True),
        ("layout", CASES / "space.json", True),
        ("layout", CASES / "invalid.json", False),
    ],
)
def test_contracts(schema, case, valid):
    path = ROOT / "schemas" / f"{schema}.schema.json"
    document = json.loads(path.read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(document)
    assert (
        Draft202012Validator(document).is_valid(
            json.loads(case.read_text(encoding="utf-8"))
        )
        is valid
    )
