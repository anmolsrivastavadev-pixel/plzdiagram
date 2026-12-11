from pathlib import Path

from plzdiagram import Diagram
from plzdiagram.catalog import load_catalog

EXAMPLE = Path(__file__).parent.parent / "examples" / "hello.json"


def test_example_spec_is_valid():
    diagram = Diagram.from_file(EXAMPLE)
    assert diagram.validate() == []


def test_validator_catches_unknown_node():
    diagram = Diagram.from_dict(
        {"domain": "example", "nodes": [{"id": "a", "type": "box"}],
         "edges": [{"from": "a", "to": "zzz"}]}
    )
    issues = diagram.validate()
    assert len(issues) == 1 and "zzz" in issues[0].message


def test_catalog_is_empty_for_unknown_domain():
    assert load_catalog("not-a-domain") == {}
