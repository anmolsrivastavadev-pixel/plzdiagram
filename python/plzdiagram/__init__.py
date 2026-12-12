"""Validate diagram specifications using the shared Rust processor."""

from dataclasses import dataclass

from . import _native

__all__ = ["Issue", "validate"]


@dataclass(frozen=True, slots=True)
class Issue:
    code: str
    path: str
    message: str
    hint: str = ""


def validate(spec_json: str) -> list[Issue]:
    """Return structural and domain issues. Malformed specifications raise ValueError."""
    return [Issue(*fields) for fields in _native.validate_json(spec_json)]
