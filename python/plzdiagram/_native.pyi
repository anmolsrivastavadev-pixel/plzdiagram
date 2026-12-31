"""Types for the Rust extension in crates/python/src/lib.rs."""

def validate_json(text: str) -> list[tuple[str, str, str, str]]: ...
def process_json(
    data: bytes,
    render: bool,
    format: str | None = None,
    *,
    editing: bool = False,
    draft: bool = False,
) -> tuple[bool, bytes]: ...
def render_json(
    data: bytes,
    format: str,
    *,
    width: int | None = None,
    height: int | None = None,
    scale: float | None = None,
    padding: float | None = None,
    background: str | None = None,
    show_title: bool = False,
    caption: str | None = None,
    show_values: bool = False,
    high_contrast: bool = False,
    large_text: bool = False,
) -> tuple[bool, bytes]: ...
def operating_point_json(data: bytes) -> str: ...
def schema_json() -> str: ...
def catalog_json() -> str: ...
def prompt_json(text: str) -> bytes: ...
