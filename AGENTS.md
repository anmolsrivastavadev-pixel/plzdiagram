# AGENTS.md

Context for coding agents (Claude Code, OpenCode, Codex, ...) working on this repo.
Read this before changing anything. Keep it short and true; update it when reality changes.

## What plzdiagram is

An agent-first diagram framework. The AI writes **what** to draw as a JSON spec
(nodes, edges, domain); plzdiagram does the **how**: validation, layout and rendering.

Pipeline: `spec (JSON)` -> `validate` -> `layout` -> `render` (SVG, PNG from the SVG).

The validator is the heart of it. Every problem it reports must say **what** is wrong,
**where** (e.g. `edges[2]`), and **how to fix it** (e.g. the valid options), so an agent
can read the errors and correct its own spec in a loop. This is the target: today only
the unknown-reference error lists valid options; the duplicate-id error has no fix hint
yet (T3). New errors must meet the full contract.

## Status: what is built vs planned

Built (T1): package skeleton, Pydantic schema, basic validator (duplicate ids, unknown
node references), CLI with `validate`/`render` commands, tests, CI.

Stubs that raise `NotImplementedError`: `layout.layout`, `render.render_svg`, PNG output,
`mcp_server.main`. The catalog loader works but `plzdiagram/components/` has no parts yet.

Note: README.md currently describes planned features (domains, 3D viewer) as if they
exist. Don't treat it as a spec of what is built.

## Decisions

- No custom diagram language. The input is JSON validated by Pydantic.
- **The first domain is NOT picked yet.** Circuits, flowcharts, molecules are only
  examples. Do not write domain-specific code (parts, rules, layout) until the team
  picks one. Keep code domain-neutral.
- The Python library is the core. The CLI and MCP server are thin wrappers over it:
  no logic of their own.
- The MCP server is deferred to about week 7, but must ship before submission.
- JavaScript only for a browser viewer, later.

## Stack

- Python 3.10+ (CI runs 3.11 and 3.12). Build backend: hatchling.
- Pydantic v2 for the schema; PyYAML for the parts catalog.
- Layout, picked per domain: elkjs (via Node.js), Graphviz, RDKit (molecules),
  kiwisolver (constraints). Optional extras in `pyproject.toml`: `layout`, `chem`.
- Render: SVG by hand; PNG via cairosvg (extra `render`).
- CLI: argparse today; typer is planned (T12).
- MCP: official `mcp` Python SDK (extra `mcp`). SDK version not pinned yet.

## Repo layout

```
plzdiagram/
  schema.py      Pydantic models: DiagramSpec, Node, Edge (edge ends: "node" or "node.pin")
  validate.py    validate(spec) -> list[Issue]; Issue has where + message
  layout.py      layout(spec) -> LaidOut (positions, wires). Stub.
  render.py      render(laid_out, fmt) -> bytes. Stub.
  catalog.py     load_catalog(domain) reads components/<domain>/*.yaml
  diagram.py     Diagram: from_file/from_json/from_dict, validate(), render()
  cli.py         `plzdiagram validate spec.json`, `plzdiagram render spec.json -o out.svg`
  mcp_server.py  MCP server. Stub.
  components/    parts catalog, one folder per domain (empty)
examples/        example specs (hello.json)
tests/           pytest tests
assets/          logo
.github/workflows/ci.yml
```

## How to run

```bash
python3 -m venv .venv
source .venv/bin/activate
pip install -e ".[dev]"
pytest
plzdiagram validate examples/hello.json
```

## Rules

- Never push to `main`. Branch as `yourname/short-topic`, open a pull request.
- `main` is protected: changes go in by pull request, and checks `tests (3.11)` and
  `tests (3.12)` must pass. No approving review is required.
- Small PRs: one task or less. Add or update tests with every change.
- Keep README honest about what is built vs planned.
- The repo uses **SHA-256** object hashes. Clone fresh (Git 2.30+ needed). CI checks out
  with plain `git fetch`, because `actions/checkout` can't handle SHA-256; don't switch
  it back.
- Error messages are for an AI to read: specific, with location and a fix.
