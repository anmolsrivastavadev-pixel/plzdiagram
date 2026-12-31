"""The library API, loaded on first use because dataclasses is slow to import."""

from dataclasses import dataclass

from . import _native


@dataclass(frozen=True, slots=True)
class Issue:
    code: str
    path: str
    message: str
    hint: str = ""


def validate(spec_json: str) -> list[Issue]:
    """Return structural and domain issues. Malformed specifications raise ValueError."""
    return [Issue(*fields) for fields in _native.validate_json(spec_json)]


# Pickles and reprs name the public module.
Issue.__module__ = validate.__module__ = "plzdiagram"
