"""The library API. Rust does the checking, layout and drawing."""

from __future__ import annotations

import json
from collections.abc import Callable, Iterable
from copy import deepcopy
from dataclasses import dataclass
from os import PathLike
from pathlib import Path
from typing import Any, Literal, TypeAlias, TypedDict, Unpack

from . import _native, edits
from ._output import write_output

Format: TypeAlias = Literal["svg", "png", "pdf", "json"]


@dataclass(frozen=True, slots=True)
class Issue:
    """One problem: what is wrong, where (a JSON Pointer) and how to fix it."""

    code: str
    path: str
    message: str
    hint: str = ""


class Component(TypedDict):
    """A part type from the Rust catalog."""

    domain: str
    kind: str
    ports: list[str]
    # Maps a property name to its rule: a description or a list of choices.
    properties: dict[str, str | list[str]]


class DrawingOptions(TypedDict, total=False):
    """How to present a drawing. None of these change the diagram."""

    width: int  # pixels, before scale
    height: int
    scale: float
    padding: float
    background: str  # "#rrggbb" or "transparent"
    show_title: bool
    caption: str
    show_values: bool  # nominal voltages and currents on a circuit
    high_contrast: bool
    large_text: bool


class PartValues(TypedDict):
    """Values from a part's first catalog port to its second. None if unknown."""

    voltage_v: float | None
    current_a: float | None


class OperatingPoint(TypedDict):
    """Nominal DC values. They are only filled in when status is "complete"."""

    status: Literal["complete", "incomplete", "short"]
    parts: dict[str, PartValues]
    wire_voltages: list[float | None]  # one for each edge, in order
    load_resistance_ohm: float | None


class DiagramError(ValueError):
    """The diagram cannot be drawn. `issues` lists every reason."""

    issues: list[Issue]

    def __init__(self, issues: Iterable[Issue]) -> None:
        self.issues = list(issues)
        super().__init__(self.issues)

    def __str__(self) -> str:
        lines = [f"{i.code} at {i.path}: {i.message} {i.hint}" for i in self.issues]
        return "\n".join([f"cannot draw the diagram, {len(lines)} issue(s):", *lines])


class Diagram:
    """A diagram built in steps. It may be unfinished until you render it."""

    def __init__(self, domain: str = "electrical", *, title: str | None = None) -> None:
        self._spec: dict[str, Any] = {"domain": domain, "nodes": [], "edges": []}
        if title is not None:
            self._spec["title"] = title
        self._source: Path | None = None

    @classmethod
    def from_dict(cls, spec: dict[str, Any]) -> Diagram:
        """Copy a spec. Raise ValueError if its fields do not match the schema."""
        return cls.from_json(_text(spec))

    @classmethod
    def from_json(cls, text: str) -> Diagram:
        """Read a JSON spec. Raise ValueError if it does not match the schema."""
        # Rust checks the fields. The diagram itself may still have issues.
        _native.process_json(text.encode(), False, editing=True)
        spec = json.loads(text)
        # Rust also reads arrays as records, which the edits cannot use.
        if not isinstance(spec, dict) or not all(
            isinstance(item, dict) for item in spec["nodes"] + spec.get("edges", [])
        ):
            raise ValueError("expected JSON objects matching spec.schema.json")
        diagram = cls()
        diagram._spec = spec
        return diagram

    @classmethod
    def load(cls, path: str | PathLike[str]) -> Diagram:
        """Read a spec file. `save` then refuses to overwrite that file."""
        source = Path(path).absolute()
        diagram = cls.from_json(source.read_text(encoding="utf-8"))
        diagram._source = source
        return diagram

    def to_dict(self) -> dict[str, Any]:
        """Return a copy of the spec."""
        return deepcopy(self._spec)

    def to_json(self, *, indent: int | None = None) -> str:
        """Return the editable spec as JSON."""
        return _text(self._spec, indent)

    def add(
        self, id: str, type: str, /, *, label: str | None = None, **props: Any
    ) -> None:
        """Add a part or step, such as `add("R", "resistor", resistance_ohm=470)`."""
        self._edit(edits.add, id, type, label=label, props=props or ...)

    def connect(self, start: str, end: str, /, *, label: str | None = None) -> None:
        """Join two endpoints, written `ID` or `ID.port`."""
        self._edit(edits.connect, start, end, label=label)

    def edit(self, id: str, /, *, label: str | None = None, **props: Any) -> None:
        """Change a label or merge properties. None removes a property."""
        self._edit(edits.edit, id, label=label, props=props or None)

    def remove(self, id: str, /) -> None:
        """Delete a node and its edges."""
        self._edit(edits.remove, id)

    def rename(self, id: str, new_id: str, /) -> None:
        """Change a node ID and everything that refers to it."""
        self._edit(edits.rename, id, new_id)

    def disconnect(self, start: str, end: str, /, *, label: str | None = None) -> None:
        """Delete an edge. Pass a label to pick between edges with the same ends."""
        self._edit(edits.disconnect, start, end, label=label, option="label=")

    def validate(self) -> list[Issue]:
        return validate(self)

    def render(
        self, format: Format = "svg", **options: Unpack[DrawingOptions]
    ) -> bytes:
        return render(self, format, **options)

    def save(
        self, path: str | PathLike[str], **options: Unpack[DrawingOptions]
    ) -> None:
        save(self, path, **options)

    def operating_point(self) -> OperatingPoint:
        return operating_point(self)

    def _repr_svg_(self) -> str | None:
        """Draw the diagram in a notebook, or fall back to its repr."""
        try:
            return self.render().decode()
        except ValueError:
            return None

    def _edit(self, change: Callable[..., None], *args: Any, **options: Any) -> None:
        # A failed edit must leave the diagram unchanged. Copying the options
        # keeps the diagram apart from lists the caller still holds.
        spec = deepcopy(self._spec)
        change(spec, *args, **deepcopy(options))
        self._spec = spec

    def __repr__(self) -> str:
        nodes, edges = len(self._spec["nodes"]), len(self._spec.get("edges", []))
        return f"<Diagram {self._spec['domain']!r}: {nodes} nodes, {edges} edges>"


Spec: TypeAlias = dict[str, Any] | str | Diagram


def validate(spec: Spec) -> list[Issue]:
    """Return every issue found, or an empty list.

    A circuit that cannot be drawn always has an issue. Malformed specifications
    raise ValueError.
    """
    return [Issue(*fields) for fields in _native.validate_json(_text(spec))]


def render(
    spec: Spec, format: Format = "svg", **options: Unpack[DrawingOptions]
) -> bytes:
    """Draw as "svg", "png" or "pdf", or return the resolved layout as "json".

    See DrawingOptions for the size, color and text settings. A layout has none.

    Raise DiagramError if the diagram cannot be drawn. Malformed specifications,
    unknown formats and invalid options raise ValueError.
    """
    ok, result = _native.render_json(_text(spec).encode(), format, **options)
    if not ok:
        raise DiagramError(Issue(**fields) for fields in json.loads(result))
    return result


def save(
    spec: Spec, path: str | PathLike[str], **options: Unpack[DrawingOptions]
) -> None:
    """Render to a file. The extension picks the format; .json holds the layout.

    An existing file is kept if rendering fails. The file a Diagram was loaded
    from is never overwritten.
    """
    output = Path(path)
    if not output.suffix:
        raise ValueError(f"{output}: add a .svg, .png, .pdf or .json extension")
    # Rust reports an unknown extension along with the supported ones.
    data = render(spec, output.suffix[1:], **options)  # type: ignore[arg-type]
    source = spec._source if isinstance(spec, Diagram) else None
    if source is not None and not source.exists():
        source = None
    write_output(output, source, data)


def operating_point(spec: Spec) -> OperatingPoint:
    """Calculate a circuit's nominal voltages and currents.

    This is a textbook DC model with ideal wires. The status is "incomplete" when
    a value is missing or the circuit has a part it cannot solve, such as an LED.
    """
    point: OperatingPoint = json.loads(
        _native.operating_point_json(_text(spec).encode())
    )
    return point


def schema() -> dict[str, Any]:
    """Return the JSON Schema for specs, to give to an AI or a JSON validator."""
    result: dict[str, Any] = json.loads(_native.schema_json())
    return result


def catalog(domain: str | None = None) -> list[Component]:
    """List every component type with its ports and properties."""
    entries: list[Component] = json.loads(_native.catalog_json())
    return [item for item in entries if domain is None or item["domain"] == domain]


def _text(spec: Spec, indent: int | None = None) -> str:
    if isinstance(spec, str):
        return spec
    if isinstance(spec, Diagram):
        spec = spec._spec
    if not isinstance(spec, dict):
        raise TypeError(
            f"expected a dict, a JSON string or a Diagram, not {type(spec).__name__}. "
            "Use Diagram.load(path) to read a file."
        )
    return json.dumps(spec, ensure_ascii=False, allow_nan=False, indent=indent)


# Pickles and reprs name the public module.
for _item in (
    Component,
    Diagram,
    DiagramError,
    DrawingOptions,
    Issue,
    OperatingPoint,
    PartValues,
    catalog,
    operating_point,
    render,
    save,
    schema,
    validate,
):
    _item.__module__ = "plzdiagram"
