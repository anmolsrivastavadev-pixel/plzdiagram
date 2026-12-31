"""Build, check and draw diagrams. See docs/python.md for a guide."""

from . import _native as _native

TYPE_CHECKING = False
if TYPE_CHECKING:
    from ._api import (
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
    )

__all__ = [
    "Component",
    "Diagram",
    "DiagramError",
    "DrawingOptions",
    "Issue",
    "OperatingPoint",
    "PartValues",
    "catalog",
    "operating_point",
    "render",
    "save",
    "schema",
    "validate",
]


# Loading the API on first use keeps the commands quick to start.
def __getattr__(name: str) -> object:
    if name in __all__:
        from . import _api

        value = globals()[name] = getattr(_api, name)
        return value
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def __dir__() -> list[str]:
    return sorted({*globals(), *__all__})
