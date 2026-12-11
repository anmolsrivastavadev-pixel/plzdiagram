<div align="center">
  <img src="assets/logo-square.svg" alt="plzdiagram" width="100" />

  <h3>Structured diagram generation for AI agents</h3>

  <p>
    Define <strong>what</strong> belongs in a diagram. Let <code>plzdiagram</code> handle validation, deterministic layout, and rendering.
  </p>

  <p>
    <img src="https://img.shields.io/badge/python-3.10%2B-blue?style=flat-square" alt="Python 3.10+" />
    <img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="MIT License" />
  </p>

  <p>
    <a href="#overview">Overview</a> &middot;
    <a href="#architecture">Architecture</a> &middot;
    <a href="#interfaces">Interfaces</a> &middot;
    <a href="#supported-domains">Domains</a> &middot;
    <a href="#license">License</a>
  </p>
</div>

---

## Overview

Large language models are strong at reasoning over structured text, yet unreliable when asked to author diagram geometry directly. Generating raw SVG coordinates or freeform markup forces the model to solve semantic structure and spatial layout in one pass, which leads to overlapping labels, crossed connections, detached edges, and inconsistent spacing.

`plzdiagram` splits the work in two: deciding what goes in the diagram, and deciding where it goes. An AI agent or user lists the parts, how they connect, and what kind of diagram it is in a JSON file, with no coordinates. `plzdiagram` checks the file, sends back clear errors when the agent needs to fix something, works out the same layout every time, and gives you both a layout file you can reuse elsewhere and a 2D and 3D browser viewer with SVG and PNG export.

### Pipeline Stages

1. **Specification.** The AI agent is given the list of parts it can use for the chosen diagram type and writes a JSON file describing the diagram, using the Python library or CLI.
2. **Validation and Self-Correction.** `plzdiagram` checks that the file follows the format, follows the rules for its diagram type, and connects correctly (for example, links to parts that don't exist, wrong connection points, or settings that clash). When a check fails, it returns a clear error so the agent can fix the file on its own.
3. **Deterministic Layout.** Once the file passes, layout code made for that diagram type places each part, attaches the connections, positions the labels, and draws lines that don't run into each other.
4. **Schema Output and Rendering.** The result is a JSON layout file. You can open it in the built-in viewer to explore in 2D or 3D and export images, or use it in other tools.

## Interfaces

| Category | Interface | Functionality |
| --- | --- | --- |
| **Input** | **Python Library** | Python code for building, loading, checking, and laying out diagrams from agents and scripts. |
| **Input** | **CLI** | Terminal commands for checking diagram files, creating layout files, and exporting images, by hand or in automated jobs. |
| **Output** | **Resolved Layout Schema** | A JSON file, the same every run, with the checked parts plus their positions, sizes, connection points, and line paths. |
| **Output** | **Custom Rendering App** | A 2D and 3D viewer in the browser where you can pan, zoom, move the camera, and click parts for details, with export to SVG and PNG. |

## Supported Domains

`plzdiagram` is built from add-on packs, one per diagram type. Each pack comes with ready-made parts, its own checks, and its own layout rules.

| Domain | Scope |
| --- | --- |
| **Electrical** | Circuit diagrams with electronic parts, labeled pins, and straight, right-angled wires that don't overlap or cross in confusing ways. |
| **Flowchart** | Step-by-step process diagrams with standard shapes, yes/no branches, labeled arrows, and a clear top-to-bottom flow. |
| **Math** | Graphs, geometry drawings, and coordinate grids, a simpler take inspired by Manim, for clean math visuals. |

## License

MIT. See [LICENSE](LICENSE) for details.
