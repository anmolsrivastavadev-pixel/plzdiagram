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
    <a href="#domains">Domains</a> &middot;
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
duplicate node IDs and missing node references. For electrical circuits they
also check component properties, pin names and meter wiring. The desktop
project builds a minimal window. Layout, drawing, inspection, and SVG and PNG
export are planned. The geometry files in [tests/contracts](tests/contracts)
are hand-written interface examples.

## Architecture

| Location | Responsibility |
| --- | --- |
| [Rust core](crates/core/src) | Input and layout types, common validation, domain and export interfaces |
| [Built-in domains](crates/domains/src) | Electrical catalog, validation and schema generation, plus reserved domains |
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
code, a JSON Pointer path, and a message. Exit code 0 means no issues, 1
means validation found problems, and 2 means the input could not be read or
parsed. Electrical wires require named pins. Other domains still allow
optional, unchecked port suffixes.

**Migration** — `validate(json_text)` replaces the prototype `Diagram` and
Pydantic model imports. Unknown fields outside `props` are rejected. Electrical
nodes also restrict `props` by type. The old catalog loader, unimplemented
`render` command, optional engines, and MCP placeholder have been removed.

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

## Domains

Start with the [electrical input guide](schemas/electrical.md) and
[component and pin reference](schemas/electrical-components.md).
The [meter example](examples/electrical/meters.json) puts an ammeter in series
and a voltmeter across two resistors. Its `props.across` list tells the
validator which path the two voltage probes should span.

```sh
uv run plzdiagram validate examples/electrical/meters.json
```

The other domains wait until circuits work end to end.

| Domain | Intended scope |
| --- | --- |
| Electrical | Typed components, named pins and meter checks today, orthogonal routing planned |
| Flowchart | Directed processes, decisions, labeled transitions and hierarchical layout |
| Math | Graphs, geometric constructions and coordinate planes |

## License

MIT. See [LICENSE](LICENSE).
