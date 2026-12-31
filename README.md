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
a desktop viewer or another application can draw. Agents can send JSON directly.
The CLI also accepts a limited set of English descriptions offline. The caller handles retries.

**Current status** — The Python library and CLI check JSON structure,
duplicate node IDs, missing node references, electrical pins, properties,
meter wiring, open or shorted circuits, nominal DC circuit checks, and flowchart node types, properties
and transition rules. Nominal physics problems are diagnostics: a structurally
valid circuit still lays out and renders while they are shown.
The Rust core lays out series-parallel circuits, five-resistor Wheatstone bridges,
layered flowcharts and Cartesian point diagrams. It exports SVG, PNG, vector PDF and resolved layout JSON. The `plz`
CLI saves named diagrams and supports all four formats through the same Rust code. The desktop
app renders electrical circuits and flowcharts with a JSON editor, examples,
diagnostics, pan/zoom, autosave, native file actions and SVG/PNG/PDF/layout
export. Electrical editing also inserts, duplicates, deletes, rotates, replaces
and renames parts, edits catalog properties, and shows nominal DC values and
wire potentials when the linear circuit can be solved. Other layouts, additional
domain rules and freeform visual editing are planned. The geometry files in [tests/contracts](tests/contracts)
are hand-written interface examples.

## Architecture

| Location | Responsibility |
| --- | --- |
| [Rust core](crates/core/src) | Input and layout types, common validation, domain and export interfaces |
| [Built-in domains](crates/domains/src) | Registered electrical, flowchart and math engines, validation, schema generation, layout and SVG drawing |
| [Export](crates/export) | Rust `render` command, encoders and file output |
| [Python bindings](crates/python) and [package](python/plzdiagram) | PyO3 bridge, Python library and `plz` and `plzdiagram` commands in one wheel |
| [Desktop app](apps/desktop) | Tauri 2 multi-domain studio, TypeScript viewer interfaces and Vite build |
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
For repeated file checks and exports, build once with `cargo build --release --locked --bin render`.
Use `target/release/render --validate examples/hello.json` or
`target/release/render examples/electrical/series-loop.json out.svg` to skip Python and Cargo startup.

```sh
cargo run --bin render -- examples/electrical/series-loop.json out.svg
cargo run --bin render -- examples/electrical/series-loop.json out.png --scale 2
cargo run --bin render -- examples/electrical/series-loop.json out.layout.json --pretty
cargo run --bin render -- examples/electrical/series-loop.json out.pdf --margin 18
cargo run --bin render -- examples/flowchart/review-loop.json flowchart.svg
```

| Electrical example | Input | Drawing |
| --- | --- | --- |
| Series LED | [JSON](examples/electrical/series-loop.json) | [SVG](examples/electrical/series-loop.svg) |
| Parallel LEDs | [JSON](examples/electrical/parallel.json) | [SVG](examples/electrical/parallel.svg) |
| Parallel resistors | [JSON](examples/electrical/parallel-resistors.json) | [SVG](examples/electrical/parallel-resistors.svg) |
| Voltage divider | [JSON](examples/electrical/voltage-divider.json) | [SVG](examples/electrical/voltage-divider.svg) |
| Wheatstone bridge | [JSON](examples/electrical/wheatstone-bridge.json) | [SVG](examples/electrical/wheatstone-bridge.svg) |
| Loaded battery | [JSON](examples/electrical/loaded-battery.json) | [SVG](examples/electrical/loaded-battery.svg) |
| RC circuit | [JSON](examples/electrical/rc.json) | [SVG](examples/electrical/rc.svg) |
| Ammeter and voltmeter | [JSON](examples/electrical/meters.json) | [SVG](examples/electrical/meters.svg) |

| Flowchart example | Input | Drawing |
| --- | --- | --- |
| Review loop | [JSON](examples/flowchart/review-loop.json) | [SVG](examples/flowchart/review-loop.svg) |

Explore the [circuit gallery](docs/gallery.md) for five classroom examples with
expandable JSON. Rebuild it with `python3 scripts/demo_gallery.py`.

Open the [offline gallery](examples/gallery.html) in a browser to search all
the working circuit examples and download their JSON. Rebuild the page with
`cargo run --locked --example gallery` after changing an example or drawing.

The [broken circuits](examples/broken/README.md) are the same five with a
typical agent mistake in each. The validator reports every one with a path and
a repair hint, and the tests check that the repair renders.

See the [export guide](crates/export/README.md) for Rust usage, options,
limits and generated examples.

For multiple batteries, the first battery in node order anchors the left side.
Grounding a battery’s negative pin selects it as the reference instead.
Additional batteries can sit in series or in parallel. Their pin connections
set their orientation. The [Wheatstone bridge](docs/layout.md#draw-a-wheatstone-bridge)
uses one battery and five resistors.

### Python library and CLI

Run from the repository root. The standard CPython test range is 3.11–3.15.

```sh
uv sync --locked --python 3.13
uv run plzdiagram validate examples/hello.json
uv run python -m pytest -q
uv run maturin build --locked --out dist
```

```python
from plzdiagram import Diagram

d = Diagram("electrical")
d.add("B", "battery", voltage_v=9)
d.add("R", "resistor", resistance_ohm=470)
d.connect("B.positive", "R.a")
d.connect("R.b", "B.negative")
d.save("loop.svg")
```

The functions `validate`, `render`, `save` and `operating_point` accept a dict, a JSON
string or a `Diagram`. `catalog` lists the parts and `schema` returns the input
format. If a diagram cannot be drawn, `DiagramError` carries the list of issues. See the [Python guide](docs/python.md).

`plz validate` and `plzdiagram validate` write a JSON list of issues to
standard output. Each issue has a code, a JSON Pointer path, a message, and
a repair hint.

An edge endpoint can name a whole node or one of its ports. In the
`electrical` domain, `battery` has `positive` and `negative`, `resistor`
has `a` and `b`, and `led` has `anode` and `cathode`. Pin names are
case-sensitive. For example, if a wire names `light.positive` on an LED,
the checker points to that wire's `from` or `to` field and lists
`light.anode` and `light.cathode` as replacements. Use the `custom` placeholder for a whole-node connection without pins. Domains without a catalog still
accept nonempty port names.

**Migration** — The current `Diagram` replaces the prototype class and
Pydantic model imports. Unknown fields outside `props` are rejected. The old
catalog loader, optional engines, and MCP
placeholder have been removed.

### CLI command flowchart

After `uv sync`, activate the virtual environment or prefix each command with
`uv run`. Run `plz --help` for an overview or `plz COMMAND --help` for details.

```mermaid
flowchart TD
    entry["plz"] --> manage["Manage diagrams"]
    manage --> new["new NAME [--domain DOMAIN | --from SPEC | --prompt TEXT]"]
    manage --> select["use NAME"]
    manage --> list["list"]
    new --> active["Active diagram"]
    select --> active
    list --> names["Names with * beside the active one"]
    entry --> catalog["catalog [TYPE] [--domain DOMAIN] [--json]"]
    entry --> prompt["prompt TEXT [-o FILE]"]
    entry --> batch["batch FILE"]
    batch -->|One command per line| entry
    entry --> target["-d NAME or --diagram NAME"]
    active --> work{"Choose a command"}
    target --> work
    work --> add["add ID TYPE [--label TEXT] [--props JSON]"]
    work --> wire["connect FROM TO [--label TEXT]"]
    work --> change["edit, rename, remove, disconnect"]
    change --> save
    work --> history["undo or redo"]
    work --> show["show"]
    show --> json["JSON spec on stdout"]
    add --> save["Rust validates before saving"]
    wire --> save
    work --> check["validate"]
    work --> draw["render [-o FILE]"]
    entry --> help["[COMMAND] -h or --help"]
    entry --> direct["Supply a complete spec"]
    direct --> validate["validate SPEC"]
    direct --> render["[render] SPEC [-o FILE]"]
    check --> issues["JSON issue list on stdout"]
    validate --> issues
    draw --> export["Rust layout and export"]
    render --> export
    export --> out["SVG, PNG, PDF or layout JSON on stdout or in FILE"]
    export -->|Invalid diagram| issues
    save -->|Invalid edit| issues
```

`SPEC` means a JSON file path, a quoted JSON object, or `-` to read UTF-8 JSON
from stdin. `-o` and `--output` are equivalent. Use `-h` or `--help` with any
command. Choose a new path or a writable regular file. The command refuses
symbolic links, the input file and the workspace database. On Unix it keeps an
existing file’s permissions and uses the usual creation mask for new files.

Circuits, flowcharts and coordinate diagrams support the same output formats.
Use `-o` with a `.svg`, `.png`, `.pdf` or `.layout.json` file to select the format.
A plain `.json` output also contains the resolved layout. Use `show` for the
original named spec. Standard output and extensionless paths default to SVG.
Pass `--format svg|png|pdf|json` to override the extension or choose a format
for standard output.

#### Start with a short English description

```sh
plz prompt "Draw a 9V battery connected to a 470 ohm resistor and a red LED in series"
plz prompt "Flowchart: Draft -> Review -> Publish" -o review.svg
plz new pair --prompt "A 9V battery and two 100 ohm resistors in parallel"
plz show
```

`prompt` prints a JSON spec by default. With `-o` it renders directly, so a
`.json` output file contains the resolved layout. Use `new NAME --prompt` to
keep an editable diagram. Parsing runs locally using a fixed set of phrases
for circuits and linear flowcharts. See [supported prompts](docs/prompts.md)
for examples and limits. Use JSON for other requests.

#### Build a circuit in short steps

```sh
plz new lamp
plz add B battery --props '{"voltage_v":9}'
plz add R resistor --props '{"resistance_ohm":470}'
plz add D led --props '{"color":"red"}'
plz connect B.positive R.a
plz connect R.b D.anode
plz connect D.cathode B.negative
plz validate
plz render -o lamp.svg
```

A new diagram defaults to `electrical`. Each edit checks the spec before
saving. You can leave a circuit unfinished between commands. In particular,
`add` and `connect` let you wire a meter one lead at a time. Once both leads
are connected, the edit must pass the meter wiring checks. `validate` and
`render` always require both leads. Both also check that the wiring forms a
supported circuit, so they report open loops, shorted parts and a missing battery.

```sh
plz new second --from examples/electrical/series-loop.json
plz list
plz -d lamp show > lamp.json
plz use lamp
plz --diagram second render --output second.svg
```

#### Find components and edit a saved diagram

Run `plz catalog` to see the built-in types. Narrow the results by domain or
type, and add `--json` for programs. These commands work outside a workspace.

```sh
plz catalog --domain electrical
plz catalog led --json
plz catalog --domain flowchart
```

Continue with the lamp above. Each successful edit is saved immediately.

```sh
plz use lamp
plz edit R --props '{"resistance_ohm":680,"power_w":0.5}' --label "Limiter"
plz edit R --props '{"power_w":null}'
plz rename R R1
plz disconnect R1.b D.anode
plz undo
plz remove D
plz undo
plz redo
plz undo
plz render -o revised.svg
```

- `edit` merges properties. Set a property to `null` to remove it.
- `rename` updates edge endpoints and voltmeter measurement lists.
- `disconnect` uses the stored endpoint order. Use `--label TEXT` when multiple
  labels match the endpoints, or `--label ""` for an unlabeled edge.
  Identical matches are removed together.
- `remove` deletes a node and its incident edges. When a voltmeter measures
  that part, update or remove the meter first.
- `undo` and `redo` persist separately for each diagram, including across CLI
  invocations. A new edit clears that diagram’s redo history. Failed edits and
  unchanged values preserve it. For example, `plz -d lamp undo` leaves the
  active diagram selection alone.

#### Build a flowchart in short steps

```sh
plz new review --domain flowchart
plz add check decision --label "Ready?"
plz add done end
plz connect check done --label yes
plz connect check check --label no
plz render -o review.svg
```

Use whole node IDs for transitions. Each named branch from the same decision
needs a distinct label. Rejected edits leave the saved diagram intact.

The current directory's `.plz/diagrams.db` holds the diagrams and selection
between runs. `new` creates and selects a fresh name. `use` switches to an
existing name. In separate terminals, pass `-d NAME` before a command to
work on a specific diagram without changing the selection. Use `show` to
export the JSON for sharing or version control.

#### Plot points and line segments

```sh
plz new plot --domain math
plz add A point --props '{"x":-2,"y":1}'
plz add B point --props '{"x":3,"y":4}'
plz connect A B --label "AB"
plz render -o plot.svg
```

See the [math input guide](schemas/math.md) and [triangle example](examples/math/triangle.json).

#### Run several commands in one process

`plz batch FILE` skips the startup cost of a separate process for each command.
Write one JSON array of arguments per line, without `plz` itself. JSON values
such as `--props` stay quoted strings. Blank lines are ignored.

```sh
cat > lamp.jsonl <<'EOF'
["new","lamp2"]
["add","B","battery","--props","{\"voltage_v\":9}"]
["add","R","resistor","--props","{\"resistance_ohm\":470}"]
["connect","B.positive","R.a"]
["connect","R.b","B.negative"]
["render","-o","lamp2.svg"]
EOF
plz batch lamp.jsonl
```

Each edit gets the same validation, save and undo history as a separate command.
Output appears in line order. The batch stops at the first failure, keeps the earlier
changes, names the line on stderr and exits with that command's code. This
includes `validate` when it finds issues. After fixing the problem, run a batch
from that line on, because repeating the earlier lines would apply them twice.

Standard input stays free for a spec, as in `["new","loop","--from","-"]`. Only
one line per batch can read it. A batch cannot run another batch.

#### Send a whole diagram in one process

```sh
plz examples/electrical/series-loop.json -o loop.svg
plz examples/electrical/series-loop.json -o loop.png
plz render examples/flowchart/review-loop.json -o review.pdf
plz render examples/flowchart/review-loop.json -o review.layout.json
plz validate '{"domain":"electrical","nodes":[]}'
plz - -o loop.svg < examples/electrical/series-loop.json
```

For large agent requests, pipe one complete spec to `plz -` or `plz validate -`
to avoid shell argument limits. These commands pass the input bytes directly
to Rust and skip workspace storage. Use `plz new NAME --from -` to keep an
editable copy instead.

On success, render writes the requested format and validate prints `[]` (exit 0).
Processor issues go to stdout as JSON (exit 1). Malformed input, unsupported
formats, encoding errors and I/O failures go to stderr (exit 2). Use `-o FILE`
to preserve an existing file if rendering fails. A rejected edit leaves the
saved diagram unchanged.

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

Use `npm run tauri -- dev` for a local development window. The app uses the
Rust domain layouts and SVG renderers directly. The TypeScript shell handles
editing, diagnostics, pan/zoom and inspection.

Open **Wheatstone bridge** and select R5. Both pins are at 3 V, so its current
is zero. Change R2 to 2000 Ω in the inspector to unbalance the bridge. With
**Values** enabled, R5 now shows about 287 mV and 611 µA.

Drag the slider under a battery's voltage or a resistor's or lamp's resistance to
watch the diagram and readings change. Resistance steps through standard E12 values
from 1 Ω to 1 MΩ, and voltage through half volts up to 24 V. Type in the box for
any other value. One drag is one **Undo**.

Click an issue about a part to select it and scroll the inspector to the field
the issue names. The matching JSON key is selected too when the editor is open.

If the inspector cannot use a value, such as `abc` for a resistance, it says what
to enter and keeps the old value in the diagram. The Issues panel lists the edit
as not applied while the rejected value is visible.

Flowcharts use the same JSON, diagnostic, file and export workflow as circuits.
The inspector lets you edit node type, ID and label.
Choose **New**, then **Circuit** or **Flowchart**, to start either type from any
document. In a flowchart, choose a type and **Add node** to create a node even
in an empty chart. Deleting a node also removes its incoming and outgoing
transitions. **Undo** restores them together.

The file and history buttons sit in the title row, so they stay available when
**JSON** (Ctrl/⌘+B) hides the editor.

**Save** keeps an editable copy of the diagram. **Export > Layout** writes
layout data instead: the diagram plus positions and wire routes. Opening or
dropping a layout export loads the diagram inside it as a new, unsaved document,
so the first **Save** asks for a filename and the export is left alone.

Select a flowchart node, choose a destination in the inspector, enter an optional
label and click **Add transition**. Click an arrow or its label to edit either
endpoint, change the label or delete that transition. **W** and **Shift+W** cycle
through transitions. The inspector shows Rust validation errors before applying
an invalid edit. Click a transition diagnostic to repair it in the inspector.

Future performance checks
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

See the [electrical input guide](schemas/electrical.md), [meter example](examples/electrical/meters.json),
[flowchart input guide](schemas/flowchart.md) and [review-loop example](examples/flowchart/review-loop.json).

Rust callers can look up a domain in `plzdiagram_domains::BUILTINS`. Each
implemented domain exposes its catalog, validator and layout through
`Builtin::engine`. Validation still checks IDs and references for unknown
domains. Layout requires a registered engine.

All three domains support CLI rendering. Desktop editing covers circuits and flowcharts.

| Domain | Scope |
| --- | --- |
| Electrical | Typed components, labeled pins and orthogonal wires |
| Flowchart | Directed processes, decisions, labeled transitions and layered layout |
| Math | Cartesian points and line segments. Function plots and geometric constructions are planned. |

## License

MIT. See [LICENSE](LICENSE).
