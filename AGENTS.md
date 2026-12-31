# AGENTS.md

Context for coding agents (Claude Code, OpenCode, Codex, ...) working on this repo.
Read this before changing anything. Keep it short and true; update it when reality changes.
README.md has the full setup and check commands; this file is the summary.

## What plzdiagram is

An agent-first diagram framework. The AI writes **what** to draw as a JSON spec
(nodes, edges, domain); plzdiagram does the **how**: validation, then a deterministic
layout that a viewer or another app can draw.

The validator is the heart of it. Every problem it reports should say **what** is wrong,
**where** (a JSON Pointer such as `/edges/0/to`), and **how to fix it**, so an agent can
read the errors and correct its own spec in a loop. Each issue has a `code`, a `path`, a `message`, and a repair `hint`.

## Status: what is built vs planned

Built:
- Rust core: spec and layout types, validation of duplicate node IDs (`duplicate_id`)
  and unknown edge endpoints (`unknown_node`). Catalog-backed validation checks port names
  (`unknown_port`; skipped for an unknown type, which gets one `unknown_component`
  with a "Did you mean" hint). The electrical catalog defines pins and typed properties for the first 11 parts.
  Rust checks voltmeter paths, ammeter placement and nominal single-battery DC operating points
  after pin validation. Exact checks cover linear series-parallel circuits and five-resistor
  Wheatstone bridges with positive resistances. Diode safety
  rules reject missing or shared current limiters without solving nonlinear current.
- Electrical layout (`electrical::layout::layout`): pins joined by wires
  form nets. Parts reduce to a series/parallel tree or a Wheatstone bridge with
  two upright resistor pairs and a horizontal resistor joining their midpoints. A plain
  series loop goes clockwise around a grid rectangle; parallel branches become a ladder
  of upright rungs between rails, nested blocks included. Right-angle wires, one route
  per spec edge. Other bridges, dead ends, separate loops, shorted parts or battery, dangling
  pins return `unsupported_topology`. The first battery anchors the loop unless
  a different negative terminal is grounded. Other batteries keep their pin
  orientation as two-pin elements. Ground taps share the return rail. Nominal
  physics findings do not block layout or rendering of a structurally valid circuit.
  The `plz` CLI uses `resolve_layout` and `plzdiagram_export` via PyO3.
  Electrical and flowchart register their catalogs, validators and layouts in `BUILTINS`.
- Flowchart validation and layered layout (`flowchart::layout::layout`): node types are
  `start`, `process`, `decision` and `end`; whole-node transitions reject invalid
  direction, unsupported props and duplicate decision labels. Layout is deterministic,
  including disconnected graphs and cycles. `flowchart::svg` draws rounded endpoints,
  process rectangles, decision diamonds and orthogonal arrows.
- Export resolved layouts via `plzdiagram_export::ExportOptions` (core `Exporter`).
  Rust `render` supports validation with `--validate`, SVG, PNG, PDF and resolved layout JSON. The drawing
  formats use the electrical or flowchart SVG renderer. Keep the default SVG byte-stable against
  `examples/electrical/series-loop.svg` and `parallel.svg`. Regenerate with
  `UPDATE_GOLDEN=1 cargo test --locked` and inspect the result before committing.
- Python wheel (PyO3 + maturin): the library, `plz` and `plzdiagram`. The library has
  `validate`, `render`, `save`, `operating_point`, `catalog`, `schema`, the `Diagram` builder and `DiagramError`,
  which carries the issues when a diagram cannot be drawn. See docs/python.md.
  `validate` reports every circuit that cannot be drawn. Saved CLI edits use
  `validate_edit` and the desktop editor uses `validate_draft`, which accept unfinished circuits.
  Both commands validate and render files, inline JSON,
  stdin or named diagrams in the current directory's `.plz/diagrams.db`.
  Output defaults to SVG. The output extension or `--format` selects SVG, PNG,
  PDF or resolved layout JSON.
  Named diagrams support add, connect, edit, rename, remove, disconnect and
  persistent undo/redo. Both commands support `batch FILE` with one JSON argument
  array per line and stop on the first failure. Catalog lists built-in components. Prompt handles a
  limited set of English circuit and flowchart descriptions. See README.md.
- Math validation, layout and export for Cartesian points and segments. See schemas/math.md.
- Generated JSON Schemas (`schemas/`) and TypeScript types for the desktop app.
- Tauri 2 desktop app that renders electrical circuits and flowcharts through the Rust core, with
  examples, JSON editing, clickable diagnostics that reveal the exact JSON key, pan/zoom,
  autosave with unsaved-change state and replacement prompts, SVG/PNG/PDF/layout export,
  native spec open/save and drag-and-drop opening. New offers a starter circuit or
  flowchart from any document. Electrical editing adds pin-targeted series insertion,
  parallel insertion, ground taps, branch duplication, deletion/rotation/replacement,
  reference-safe renaming, undo/redo and a component inspector for labels and catalog-backed
  properties, with sliders for battery voltage and resistor or lamp resistance.
  Flowcharts use the same JSON editor, diagnostics, selection, inspector editing
  of type, ID and label, pan/zoom, file and export workflow. Add flowchart nodes
  from the catalog and delete them together with their incident transitions.
  Select an arrow or its label to change or delete a transition. The inspector
  checks new and edited transitions with Rust before committing them.
Planned, not built: more general networks, function plotting, geometric constructions
and freeform visual editing.
Electrical circuits is the first domain (team decision, 2026-12-12); flowchart is the second.
The old Pydantic models, catalog loader and MCP placeholder were
removed when the core moved to Rust.

## Decisions

- No custom diagram language. Input is JSON checked against the schema.
- The Rust core is the single source of truth. Python and the desktop app are thin
  front ends over it with no logic of their own.
- The Rust models define the format. After changing a field, regenerate the schemas
  and TypeScript types and commit them together (CI fails on drift).
- The first domain is electrical circuits (decided 2026-12-12). Its catalog, rules
  and layout go in `crates/domains` (`electrical`). Flowchart follows the same
  domain-local pattern. Keep core code domain-neutral,
  with Cartesian point and segment logic in `math`.
- Circuit layout is our own Rust code, not an outside layout library (decided
  2026-12-12). It places parts the way a physics textbook does: the source on the
  left, the main loop around it, parallel branches as rungs of a ladder, all on a
  grid, with straight right-angle wires. ELK (via elkjs) is only a fallback if this
  fails. The SVG exporter is Rust too.

## Repo layout

```
crates/core/       Rust: model.rs (spec + layout types), validate.rs, Domain and
                   Exporter traits
crates/domains/    Rust: built-in catalogs and validation, electrical/flowchart/math layout.rs and svg.rs,
                   shared SVG canvas, schema.rs, bin/schemas.rs (writes schemas/)
crates/export/     Rust: export options, native encoders, file output and bin/render.rs
crates/python/     Rust: PyO3 bridge, builds plzdiagram._native
python/plzdiagram/ Python: _api.py (library), edits.py (shared by library and CLI), _output.py,
                   cli.py, workspace.py, _native.pyi (types for the Rust bridge)
apps/desktop/      Tauri 2 app: src-tauri/ (Rust), src/ (TypeScript, Vite),
                   src/generated/ (types made from the schemas)
schemas/           spec.schema.json, layout.schema.json (generated) + README on coordinates
examples/          hello.json, electrical/meters.json, series-loop.json, parallel.json, parallel-resistors.json and loaded-battery.json (+ .svg golden files)
                   electrical/wheatstone-bridge.json and flowchart/review-loop.json (+ .svg golden files)
                   broken/: five demo circuits with one mistake each + expected issues
tests/             Python tests; tests/contracts/ hand-written JSON fixtures
```

## How to run

Needs Git with SHA-256 support, rustup (toolchain is pinned in `rust-toolchain.toml`),
uv, and Node.js 24 for the desktop app.

```bash
uv sync --locked --python 3.13
uv run plzdiagram validate examples/hello.json
uv run python -m pytest -q
cargo test --locked
```

After changing Rust models:

```bash
cargo run --locked --bin schemas
npm run contracts --prefix apps/desktop
```

Desktop: `cd apps/desktop && npm ci && npm run tauri -- dev`.

Before pushing, also run `cargo fmt --all --check`, `uv run ruff check python tests`
and the clippy commands in README.md.

## Rules

- Never push to `main`. Branch as `yourname/short-topic`, open a pull request.
- `main` requires a pull request and the four CI checks
  `Build and test on ubuntu-24.04`, `windows-2025`, `macos-15` and `macos-15-intel`.
  Each one runs Rust tests, schema drift, ruff, the wheel on Python 3.11 to 3.15,
  a desktop build and clippy. A new push cancels older CI runs for that PR or
  for main. Check the latest commit before retrying a cancelled job.
- Small PRs: one task or less. Add or update tests with every change.
- Keep README honest about what is built vs planned.
- The repo uses **SHA-256** object hashes. Clone fresh. CI checks out with plain
  `git fetch`, because `actions/checkout` can't handle SHA-256; don't switch it back.
- Error messages are for an AI to read: specific, with location and a fix.
