"""The validator: finds mistakes in a spec and explains them clearly.

Messages are written for an AI agent to read and fix, so be specific:
say what is wrong, where, and what would be valid instead.
"""

from __future__ import annotations

from dataclasses import dataclass

from plzdiagram.schema import DiagramSpec


@dataclass
class Issue:
    where: str
    message: str

    def __str__(self) -> str:
        return f"{self.where}: {self.message}"


def validate(spec: DiagramSpec) -> list[Issue]:
    issues: list[Issue] = []

    seen: set[str] = set()
    for i, node in enumerate(spec.nodes):
        if node.id in seen:
            issues.append(Issue(f"nodes[{i}]", f"duplicate id '{node.id}'"))
        seen.add(node.id)

    for i, edge in enumerate(spec.edges):
        for end in (edge.source, edge.target):
            node_id = end.split(".", 1)[0]
            if node_id not in seen:
                issues.append(
                    Issue(
                        f"edges[{i}]",
                        f"'{end}' points to unknown node '{node_id}'. "
                        f"Known nodes: {sorted(seen)}",
                    )
                )

    # TODO: check node types and pin names against the catalog.
    return issues
