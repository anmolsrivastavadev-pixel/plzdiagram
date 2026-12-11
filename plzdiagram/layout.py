"""Layout: decide where every node and wire goes.

Each domain will get the engine that suits it best. Candidate engines:
  ELK / Graphviz -> boxes-and-arrows style layouts
  kiwisolver     -> constraint-based positioning
  RDKit          -> 2D coordinates for molecules
"""

from __future__ import annotations

from dataclasses import dataclass, field

from plzdiagram.schema import DiagramSpec


@dataclass
class LaidOut:
    spec: DiagramSpec
    positions: dict[str, tuple[float, float]] = field(default_factory=dict)
    wires: list[list[tuple[float, float]]] = field(default_factory=list)


def layout(spec: DiagramSpec) -> LaidOut:
    """TODO: pick an engine by spec.domain and compute real positions."""
    raise NotImplementedError(f"layout for domain '{spec.domain}' is not built yet")
