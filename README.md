<div align="center">
  <img src="assets/logo-square.svg" alt="plzdiagram" width="100" />

  <h3>Structured diagram generation for AI agents</h3>

  <p>
    Define <strong>what</strong> belongs in a diagram. Let <code>plzdiagram</code> handle validation, deterministic layout, and rendering.
  </p>

  <p>
    <a href="https://github.com/anmolsrivastavadev-pixel/plzdiagram/actions/workflows/ci.yml"><img src="https://github.com/anmolsrivastavadev-pixel/plzdiagram/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI" /></a>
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

`plzdiagram` separates semantic specification from spatial execution. An AI agent or user describes components, relationships, and domain intent in a typed JSON specification without manual coordinates. `plzdiagram` validates the specification, returns structured diagnostics whenever the agent needs to self-correct, resolves deterministic layout geometry, and outputs both a portable layout schema and an interactive 2D and 3D browser viewer with SVG and PNG export.

### Pipeline Stages

1. **Specification.** The AI agent receives component definitions from the domain catalog as context and produces a declarative JSON specification via the Python library or CLI.
2. **Validation and Self-Correction.** `plzdiagram` checks schema conformance, domain constraints, and connectivity (such as missing node references, invalid port assignments, or conflicting parameters). Failed checks return structured error messages so the agent can revise the specification automatically.
3. **Deterministic Layout.** Validated specifications are solved by domain-specific layout and geometry engines that compute component placement, port attachments, label positioning, and collision-free edge routing.
4. **Schema Output and Rendering.** The framework emits a resolved JSON layout schema that loads directly into the custom rendering application for interactive 2D and 3D inspection and static export, and remains portable for external rendering pipelines.

## Interfaces

| Category | Interface | Functionality |
| --- | --- | --- |
| **Input** | **Python Library** | Programmatic API for constructing, loading, validating, and laying out diagram specifications inside agent workflows and scripts. |
| **Input** | **CLI** | Command-line interface for validating specifications, emitting resolved schemas, and triggering exports from local or automated workflows. |
| **Output** | **Resolved Layout Schema** | Deterministic JSON representation containing validated semantic elements alongside computed coordinates, bounds, ports, and routed edges. |
| **Output** | **Custom Rendering App** | Interactive browser-based 2D and 3D viewer supporting pan, zoom, camera navigation, and element inspection, with export to SVG and PNG. |

## Supported Domains

`plzdiagram` is organized around extensible domain packs, each supplying prebuilt component catalogs, validation rules, and tailored layout behavior.

| Domain | Scope |
| --- | --- |
| **Electrical** | Circuit schematics with typed electronic components, labeled pins and ports, and orthogonal wire routing that avoids collisions and ambiguous junctions. |
| **Flowchart** | Directed process and logic diagrams with standard node shapes, decision branches, labeled transitions, and hierarchical flow layout. |
| **Math** | Graphs, geometric constructions, and coordinate planes on a simpler, lightweight scale inspired by Manim for clean mathematical visualization. |

## License

MIT. See [LICENSE](LICENSE) for details.
