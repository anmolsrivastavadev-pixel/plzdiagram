"""Render: turn a laid-out diagram into SVG (and PNG from the SVG)."""

from __future__ import annotations

from plzdiagram.layout import LaidOut


def render_svg(diagram: LaidOut) -> str:
    """TODO: draw each part's symbol and each wire as SVG."""
    raise NotImplementedError


def render(diagram: LaidOut, fmt: str = "svg") -> bytes:
    if fmt == "svg":
        return render_svg(diagram).encode("utf-8")
    if fmt == "png":
        # TODO: convert the SVG with cairosvg.
        raise NotImplementedError
    raise ValueError(f"unknown format '{fmt}', use 'svg' or 'png'")
