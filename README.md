<div align="center">
  <img src="assets/logo-square.svg" alt="plzdiagram" width="100" />

  <h3>Structured diagram generation for AI agents</h3>

  <p>
    Define <strong>what</strong> belongs in a diagram. Let <code>plzdiagram</code> handle validation, deterministic layout, and rendering.
  </p>

  <p>
    <a href="https://github.com/anmolsrivastavadev-pixel/plzdiagram/actions/workflows/ci.yml"><img src="https://github.com/anmolsrivastavadev-pixel/plzdiagram/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI" /></a>
    <img src="https://img.shields.io/badge/python-3.11%2B-blue?style=flat-square" alt="Python 3.11+" />
    <img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="MIT License" />
  </p>

  <p>
    <a href="#overview">Overview</a> &middot;
    <a href="#architecture">Architecture</a> &middot;
    <a href="#development">Development</a> &middot;
    <a href="#planned-domains">Domains</a> &middot;
    <a href="#license">License</a>
  </p>
</div>

---

## Overview

An agent describes the parts of a diagram and how they connect. The goal of
`plzdiagram` is to turn those instructions into a deterministic layout that
a desktop viewer or another application can draw. The agent handles prompts
and retries outside the project.

**Current status** — The Python library and CLI check JSON structure,
duplicate node IDs, missing node references and electrical pins, properties and meter wiring.
The desktop project builds a minimal window. The Rust core can lay out electrical
series-parallel circuits, including ladder rungs, and export SVG, PNG, vector PDF and resolved layout JSON. Python and the
desktop app do not expose rendering yet. Other layouts, additional domain rules, viewer
drawing and inspection are planned. The geometry files in [tests/contracts](tests/contracts)
are hand-written interface examples.

## Architecture

| Location | Responsibility |
| --- | --- |
| [Rust core](crates/core/src) | Input and layout types, common validation, domain and export interfaces |
| [Built-in domains](crates/domains/src) | Electrical catalog, validation, schema generation, layout and SVG drawing |
| [Export](crates/export) | Rust `render` command, encoders and file output |
| [Python bindings](crates/python) and [package](python/plzdiagram) | PyO3 bridge, Python library and `plzdiagram` command in one wheel |
| [Desktop app](apps/desktop) | Tauri 2 shell, TypeScript viewer interfaces and Vite build |
| [Schemas](schemas) | Generated JSON Schema contracts for agents and external consumers |

The processor owns the resolved geometry. The viewer will accept either a
specification to process or an already resolved layout to inspect. External
tools can consume the same layout without running the desktop app. The
[contract notes](schemas/README.md) explain coordinates and versioning.

The desktop app has its own Cargo lockfile so Python builds do not resolve
Tauri dependencies. Both builds use the same Rust source. When changing
shared dependencies, review both lockfiles and regenerate the contracts.

## Development

Use Git with SHA-256 support, [rustup](https://rustup.rs/) and
[uv](https://docs.astral.sh/uv/). A normal clone inherits this repository's
object format. Check it with `git rev-parse --show-object-format`.
The pinned Rust toolchain loads through rustup.

### Rust export

The pinned Rust toolchain is sufficient. Run these from the repository root.

```sh
cargo run --bin render -- examples/electrical/series-loop.json out.svg
cargo run --bin render -- examples/electrical/series-loop.json out.png --scale 2
cargo run --bin render -- examples/electrical/series-loop.json out.layout.json --pretty
cargo run --bin render -- examples/electrical/series-loop.json out.pdf --margin 18
```

The electrical renderer draws all eleven catalog symbols. Use one battery
and two-pin parts in series or parallel. An optional ground connects directly
to the battery’s negative pin. Labels use the part ID and display text or a
value from the part properties. SVG includes a title and circuit description.

The canvas fits the drawing with a 20-unit margin. Use `--padding` to adjust
it. Dark backgrounds select light wires, symbols and text automatically.
Use `Canvas::dark()` in Rust or try the following command.

```sh
cargo run --locked --bin render -- examples/electrical/meters.json meters-dark.svg --background '#111827'
```

| Example | Input | Vector | Raster |
| --- | --- | --- | --- |
| Series loop | [JSON](examples/electrical/series-loop.json) | [SVG](examples/electrical/series-loop.svg) | [PNG](examples/electrical/series-loop.png) |
| Parallel LEDs | [JSON](examples/electrical/parallel.json) | [SVG](examples/electrical/parallel.svg) | [PNG](examples/electrical/parallel.png) |
| Nested branches | [JSON](examples/electrical/nested-parallel.json) | [SVG](examples/electrical/nested-parallel.svg) | [PNG](examples/electrical/nested-parallel.png) |
| Ammeter and voltmeter | [JSON](examples/electrical/meters.json) | [SVG](examples/electrical/meters.svg) | [PNG](examples/electrical/meters.png) |
| Switch and lamp | [JSON](examples/electrical/switch-lamp.json) | [SVG](examples/electrical/switch-lamp.svg) | [PNG](examples/electrical/switch-lamp.png) |

See the [export guide](crates/export/README.md) for Rust usage, options,
limits and generated examples.

### Python library and CLI

Run from the repository root. The standard CPython test range is 3.11–3.15.

```sh
uv sync --locked --python 3.13
uv run plzdiagram validate examples/hello.json
uv run python -m pytest -q
uv run maturin build --locked --out dist
```

```python
from pathlib import Path
from plzdiagram import validate

issues = validate(Path("examples/hello.json").read_text(encoding="utf-8"))
```

The CLI writes a JSON list of issues to standard output. Each issue has a
code, a JSON Pointer path, a message, and a repair hint. Exit code 0 means no issues, 1
means validation found problems, and 2 means the input could not be read or
parsed.

An edge endpoint can name a whole node or one of its ports. In the
`electrical` domain, `battery` has `positive` and `negative`, `resistor`
has `a` and `b`, and `led` has `anode` and `cathode`. Pin names are
case-sensitive. For example, if a wire names `light.positive` on an LED,
the checker points to that wire's `from` or `to` field and lists
`light.anode` and `light.cathode` as replacements. Use the `custom` placeholder for a whole-node connection without pins. Domains without a catalog still
accept nonempty port names.

**Migration** — `validate(json_text)` replaces the prototype `Diagram` and
Pydantic model imports. Unknown fields outside `props` are rejected. The old
catalog loader, unimplemented `render` command, optional engines, and MCP
placeholder have been removed.

### Desktop

Install Node.js 24 and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/).
Windows builds use MSVC and WebView2. Linux builds use WebKitGTK 4.1.
On macOS install the Xcode command line tools.

```sh
cd apps/desktop
npm ci
npm test
npm run tauri -- build --debug --no-bundle -- --locked
```

Use `npm run tauri -- dev` for a local development window. The scaffold
does not select a 2D or 3D rendering library. Future performance checks
should measure time to the first usable diagram, memory, and frame times
during pan, zoom and rotation on each platform.

### Checks and contract updates

From the repository root, after installing the dependencies above, run

```sh
cargo test --locked
cargo run --locked --bin schemas
npm run contracts --prefix apps/desktop
npm run check --prefix apps/desktop
uv run cargo clippy --workspace --locked --all-targets -- -D warnings
cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --locked --all-targets -- -D warnings
```

Commit the generated schemas and TypeScript types together. CI checks for
drift, builds a desktop executable and tests the same installed wheel on
all five Python versions per target. The targets are Windows x64, Linux
x64, Apple Silicon and Intel macOS.

## Planned domains

See the [electrical input guide](schemas/electrical.md) and [meter example](examples/electrical/meters.json). The other domains wait until circuits work
end to end.

| Domain | Intended scope |
| --- | --- |
| Electrical | Typed components, labeled pins and orthogonal wires |
| Flowchart | Directed processes, decisions, labeled transitions and hierarchical layout |
| Math | Graphs, geometric constructions and coordinate planes |

## License

MIT. See [LICENSE](LICENSE).
