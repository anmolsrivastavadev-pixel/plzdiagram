"""The shape of a diagram spec. This is the JSON an AI agent writes.

Pydantic checks types for us: if a field is missing or the wrong type,
it raises a clear error before anything else runs.
"""

from __future__ import annotations

from typing import Any

from pydantic import BaseModel, ConfigDict, Field



class Node(BaseModel):
    """One thing in the diagram, such as a box in a flowchart."""

    id: str = Field(description="Unique name, e.g. 'R1'.")
    type: str = Field(description="Part type from the catalog, e.g. 'box'.")
    label: str | None = None
    props: dict[str, Any] = Field(default_factory=dict)


class Edge(BaseModel):
    """A connection. Endpoints are 'node' or 'node.pin', e.g. 'R1.a'."""

    model_config = ConfigDict(populate_by_name=True)

    source: str = Field(alias="from")
    target: str = Field(alias="to")
    label: str | None = None


class DiagramSpec(BaseModel):
    """A whole diagram: which domain it is, its nodes and its edges."""

    domain: str = Field(description="Which kind of diagram, e.g. 'flowchart'. Not fixed yet.")
    title: str | None = None
    nodes: list[Node]
    edges: list[Edge] = Field(default_factory=list)
