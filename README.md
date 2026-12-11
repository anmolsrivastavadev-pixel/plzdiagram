# plzdiagram

### Ask any AI for a diagram, get a perfect one.

The AI says *what* to draw. plzdiagram works out *how* to draw it: neat layout,
no crossed wires, no overlapping labels.

Built for the [Teens in AI hackathon](https://teens-in-ai.devpost.com/) (submissions due 15 Feb 2027).

## The idea, in plain words

When you ask an AI to draw a circuit, a flowchart or a molecule today, it usually
tries to write the picture itself (SVG coordinates, Mermaid code, and so on). That
goes wrong a lot: wires cross, labels overlap, and parts float in the wrong place.

plzdiagram splits the job in two:

1. **The AI writes a spec.** A small JSON file that says *what* is in the diagram:
   "there's a box called Idea, it connects to Plan, which connects to Build." No coordinates.
2. **plzdiagram does the rest.** It checks the spec, lays everything out neatly
   using proper layout engines, and renders an SVG or PNG.

If the spec has a mistake (say, a wire goes to a part that doesn't exist), the
**validator** sends back a clear error message. The AI reads it, fixes the spec and
tries again. That's the *self-correction loop*.

```
  AI agent ──writes──▶ JSON spec ──▶ validate ──▶ layout ──▶ render ──▶ SVG / PNG
      ▲                                  │
      └────────── error messages ◀───────┘
```

## A tiny example

```json
{
  "domain": "example",
  "nodes": [
    {"id": "idea",  "type": "box", "label": "Idea"},
    {"id": "plan",  "type": "box", "label": "Plan"},
    {"id": "build", "type": "box", "label": "Build"}
  ],
  "edges": [
    {"from": "idea", "to": "plan"},
    {"from": "plan", "to": "build"}
  ]
}
```

## How it works, step by step

1. **Spec**: an AI (or you) writes a JSON spec listing the parts and connections.
2. **Validate**: plzdiagram checks it and returns friendly, specific errors.
3. **Fix**: the AI reads the errors and corrects the spec. Repeat until it's clean.
4. **Layout**: the right engine for the domain places everything (ELK, Graphviz, RDKit, kiwisolver).
5. **Render**: out comes a crisp SVG or PNG.

We haven't picked our first domain yet (circuits, flowcharts, molecules and others are
all on the table), so the example above is deliberately plain.

## How the code is organised

| Piece | File | What it does |
|---|---|---|
| Schema | `plzdiagram/schema.py` | The shape of a valid spec, written with Pydantic |
| Diagram | `plzdiagram/diagram.py` | The main `Diagram` object you load, check and render |
| Catalog | `plzdiagram/catalog.py` | Loads part definitions (LED, resistor…) from YAML |
| Validator | `plzdiagram/validate.py` | Finds mistakes and explains them so an AI can fix them |
| Layout | `plzdiagram/layout.py` | Picks positions (ELK, Graphviz, RDKit, kiwisolver per domain) |
| Render | `plzdiagram/render.py` | Turns a laid-out diagram into SVG or PNG |
| MCP server | `plzdiagram/mcp_server.py` | Lets AI apps (like Claude) call plzdiagram as a tool |
| CLI | `plzdiagram/cli.py` | Use it from the terminal: `plzdiagram render spec.json` |
| Parts | `plzdiagram/components/<domain>/*.yaml` | Part definitions, added once we pick a domain |

The **library** is the real engine. The **MCP server** and **CLI** are thin wrappers
around it, so they stay small.

> **New words?** *JSON* is a simple text format for data. *MCP* (Model Context
> Protocol) is a standard way for AI apps to use outside tools. A *CLI* is a program
> you run by typing commands in a terminal.

## Quickstart

```bash
git clone https://github.com/anmolsrivastavadev-pixel/plzdiagram.git
cd plzdiagram
python -m venv .venv
source .venv/bin/activate        # Windows: .venv\Scripts\activate
pip install -e ".[dev]"
pytest
```

If `pytest` says everything passed, you're set up. Then try:

```bash
plzdiagram validate examples/hello.json
```

## Contributing (team)

1. Pull the latest `main`: `git pull`
2. Make a branch: `git checkout -b your-name/what-you-are-doing`
3. Make your change, run `pytest`, commit, push.
4. Open a pull request on GitHub and ask someone to review it.

## Status

Early days: most functions are stubs marked `TODO`. Pick one, open a branch, and
make it real.

## Team

- Anmol S (lead)
- tibo
- James Foxx
- TheSickPancake
- Stellarpup

## Hackathon

plzdiagram is our entry for **Teens in AI** on Devpost. The goal for the demo:
ask an AI for a diagram, and watch plzdiagram turn its spec into a clean picture,
fixing its own mistakes along the way.

## License

MIT, see [LICENSE](LICENSE).
