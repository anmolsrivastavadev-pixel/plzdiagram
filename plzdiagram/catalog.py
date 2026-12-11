"""The parts catalog: definitions of the parts a domain can use.

Each part lives in a YAML file under plzdiagram/components/<domain>/.
"""

from __future__ import annotations

from pathlib import Path
from typing import Any

import yaml

COMPONENTS_DIR = Path(__file__).parent / "components"


def load_catalog(domain: str) -> dict[str, dict[str, Any]]:
    """Load every part in a domain folder, keyed by its 'type'."""
    parts: dict[str, dict[str, Any]] = {}
    folder = COMPONENTS_DIR / domain
    if not folder.is_dir():
        return parts
    for path in sorted(folder.glob("*.yaml")):
        part = yaml.safe_load(path.read_text(encoding="utf-8"))
        parts[part["type"]] = part
    return parts
