# AGENTS.md

Context for coding agents (Claude Code, OpenCode, Codex, ...) working on this repo.
Read this before changing anything. Keep it short and true; update it when reality changes.

## What plzdiagram is

An agent-first diagram framework. The AI writes **what** to draw as a JSON spec
(nodes, edges, domain); plzdiagram does the **how**: validation, layout and rendering.

Pipeline: `spec (JSON)` -> `validate` -> `layout` -> `render` (SVG, PNG from the SVG).

The validator is the heart of it. Every problem it reports must say **what** is wrong,
**where** (e.g. `edges[2]`), and **how to fix it** (e.g. the valid options), so an agent
can read the errors and correct its own spec in a loop.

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

## Team

Anmol S (lead), tibo, James Foxx, TheSickPancake, stellarpup. Roles are proposals.

## Task list (from the onboarding guide)

| # | Task | Proposed owner |
|---|------|----------------|
| T1 | Repo, skeleton, CI (**done**) | Anmol |
| T2 | Schema v0.1: components, connections as `id.pin`, hints, groups | James |
| T3 | Validator levels 1-2 (structure, references with "did you mean") | James |
| T4 | Layout dispatcher + first domain layout | tibo |
| T5 | Final checker: no overlaps, no wire through a part, nothing off-canvas | tibo |
| T6 | SVG renderer + 2 themes | TheSickPancake |
| T7 | PNG output via cairosvg | TheSickPancake |
| T8 | Component definition format + first domain pack | Anmol, everyone |
| T9 | Validator levels 3-4 (domain rules, layout errors) | James |
| T10 | Python library: one clean public API | Anmol |
| T11 | MCP server: list_domains, list_components, describe, validate, render | stellarpup |
| T12 | CLI with typer | stellarpup |
| T13 | Self-correction demo + raw-AI comparison set | stellarpup, Anmol |
| T14 | Extra domain packs | one owner each |
| T15 | Interactive web viewer, hosted as demo link | TheSickPancake |
| T16 | Build-up video renderer (cut if late) | TheSickPancake |
| T17 | Demo video, 2-5 min | stellarpup |
| T18 | Devpost text and final submission | Anmol |

Full guide: https://claude.ai/artifact/HLvtHyFYREGrQwHppkZhxT

## Hackathon

Teens in AI Global Challenge 2027. Deadline 15 Feb 2027 (11:45 pm PKT); we aim to submit
13 Feb. Submission needs a public GitHub repo and a 2-5 min video.

Judging: AI Use & Ethics 25, Social Impact 25, Coding 20, UX & Accessibility 15,
Creativity 15. Favour work that shows the AI self-correction loop, accessibility
(readable output, alt text), and clean tested code.
