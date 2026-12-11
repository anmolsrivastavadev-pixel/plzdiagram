"""The Diagram object: load a spec, validate it, lay it out, render it."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from plzdiagram.schema import DiagramSpec
from plzdiagram.validate import Issue, validate


class Diagram:
    def __init__(self, spec: DiagramSpec) -> None:
        self.spec = spec

    @classmethod
    def from_dict(cls, data: dict[str, Any]) -> "Diagram":
        return cls(DiagramSpec.model_validate(data))

    @classmethod
    def from_json(cls, text: str) -> "Diagram":
        return cls.from_dict(json.loads(text))

    @classmethod
    def from_file(cls, path: str | Path) -> "Diagram":
        return cls.from_json(Path(path).read_text(encoding="utf-8"))

    def validate(self) -> list[Issue]:
        """Return a list of problems. Empty list means the spec is OK."""
        return validate(self.spec)

    def render(self, fmt: str = "svg") -> bytes:
        """Lay out and render the diagram. TODO: wire up layout + render."""
        from plzdiagram.layout import layout
        from plzdiagram.render import render

        return render(layout(self.spec), fmt=fmt)
