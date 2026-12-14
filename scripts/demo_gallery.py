"""Rebuild the GitHub gallery with the repository's Rust renderer."""

import json
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
DEMOS = ROOT / "examples" / "demo"
DOCS = ROOT / "docs"

# Put the two lamp diagrams side by side in the reading order.
LESSONS = {
    "led_resistor": (
        "Limiting LED current",
        "The 470 Ω resistor limits the current through the red LED on a 9 V supply.",
    ),
    "series_bulbs": (
        "Two bulbs in series",
        "The same current flows through both identical bulbs, which share the 6 V supply equally.",
    ),
    "parallel_bulbs": (
        "Two bulbs in parallel",
        "Each branch connects directly across the supply, so each bulb gets the full 6 V.",
    ),
    "meters": (
        "Measuring current and voltage",
        "The ammeter sits in series with the load and the voltmeter measures the potential difference across R1.",
    ),
    "switch_capacitor": (
        "Charging a capacitor",
        "Closing S1 charges the 100 µF capacitor through the 10 kΩ resistor with a time constant of one second.",
    ),
}


def main():
    files = {path.stem: path for path in sorted(DEMOS.glob("*.json"))}
    if not files:
        raise SystemExit(f"No circuit specs in {DEMOS}")
    names = [name for name in LESSONS if name in files]
    names.extend(name for name in files if name not in LESSONS)
    sections = [
        "# Circuit gallery",
        "Compare the wiring in each diagram, then expand its JSON to see how the parts connect.",
    ]
    # Finish rendering every input before replacing any published picture.
    with TemporaryDirectory() as tmp:
        for name in names:
            source = files[name].read_text(encoding="utf-8").strip()
            spec = json.loads(source)
            svg = Path(tmp) / f"{name}.svg"
            subprocess.run(
                [
                    "cargo",
                    "run",
                    "--quiet",
                    "--locked",
                    "--bin",
                    "render",
                    "--",
                    files[name],
                    svg,
                ],
                cwd=ROOT,
                check=True,
            )
            heading, lesson = LESSONS.get(
                name,
                (
                    name.replace("_", " ").title(),
                    spec.get("title") or f"{len(spec['nodes'])} components",
                ),
            )
            sections.extend(
                [
                    f"## {heading}",
                    lesson,
                    f"![{spec.get('title') or heading}](gallery/{svg.name})",
                    f"[Open SVG](gallery/{svg.name}) · [Open JSON](../examples/demo/{files[name].name})",
                    f"<details>\n<summary>Show circuit JSON</summary>\n\n```json\n{source}\n```\n\n</details>",
                ]
            )
        output = DOCS / "gallery"
        output.mkdir(exist_ok=True)
        for svg in Path(tmp).glob("*.svg"):
            (output / svg.name).write_bytes(svg.read_bytes())
    sections.append(
        "Rebuild this page from the repository root with `python3 scripts/demo_gallery.py`."
    )
    (DOCS / "gallery.md").write_text(
        "\n\n".join(sections) + "\n", encoding="utf-8", newline="\n"
    )


if __name__ == "__main__":
    main()
