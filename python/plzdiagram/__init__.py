from . import _native as _native

TYPE_CHECKING = False
if TYPE_CHECKING:
    from ._api import Issue, validate

__all__ = ["Issue", "validate"]


def __getattr__(name):
    if name in __all__:
        from . import _api

        value = globals()[name] = getattr(_api, name)
        return value
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def __dir__():
    return sorted({*globals(), *__all__})
