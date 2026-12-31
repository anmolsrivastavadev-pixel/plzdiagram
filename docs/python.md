# Python library

Build a diagram in Python, check it, and draw it. Rust does the checking,
layout and drawing. Follow the [setup steps](../README.md#python-library-and-cli)
first.

## Draw a circuit

```python
from plzdiagram import Diagram

d = Diagram("electrical")
d.add("B", "battery", voltage_v=9)
d.add("R", "resistor", resistance_ohm=470)
d.add("D", "led", color="red")
d.connect("B.positive", "R.a")
d.connect("R.b", "D.anode")
d.connect("D.cathode", "B.negative")

assert d.validate() == []
d.save("lamp.svg")
```

Name an endpoint `ID.port`. `catalog("electrical")` lists the ports and
properties of each part.

## Draw a flowchart

```python
from plzdiagram import Diagram

d = Diagram("flowchart", title="Review")
d.add("start", "start", label="Start")
d.add("draft", "process", label="Write a draft")
d.add("check", "decision", label="Ready?")
d.add("done", "end", label="Publish")
d.connect("start", "draft")
d.connect("draft", "check")
d.connect("check", "done", label="yes")
d.connect("check", "draft", label="no")
d.save("review.pdf")
```

## Fix a diagram that cannot be drawn

`render` and `save` raise `DiagramError`. Its `issues` list has every problem.
Each issue has a `code`, a JSON Pointer `path`, a `message` and a repair `hint`.

```python
from plzdiagram import Diagram, DiagramError

d = Diagram("electrical")
d.add("B", "battery", voltage_v=9)
d.add("R", "resistor", resistance_ohm=470)
d.connect("B.positive", "R.a")

try:
    d.render()
except DiagramError as error:
    for issue in error.issues:
        print(issue.path, issue.message, issue.hint)

d.connect("R.b", "B.negative")
svg = d.render()
```

`validate` returns the same list without raising. It can also return nominal
physics findings, such as a wrong meter reading. Those do not stop a drawing.
A diagram may be unfinished while you build it, because edits are not checked
until you call `validate`, `render` or `save`.

Malformed JSON, fields that do not match the
[schema](../schemas/spec.schema.json) and unknown formats raise a plain
`ValueError`.

## Functions

`spec` is a dict, a JSON string or a `Diagram`.

| Call | Result |
| --- | --- |
| `validate(spec)` | A list of `Issue` |
| `render(spec, format="svg")` | Bytes in `svg`, `png`, `pdf` or `json` format |
| `save(spec, path)` | A file in the format named by its extension |
| `catalog(domain=None)` | Dicts with `domain`, `kind`, `ports` and `properties` |

The `json` format is the resolved layout, with positions and wire routes. Use
`to_json()` for the spec you can edit.

`save` replaces an existing drawing only after rendering succeeds. It refuses
symbolic links and the file that `Diagram.load` read.

## Diagram methods

| Method | Use |
| --- | --- |
| `add(id, type, label=None, **props)` | Add a part or step |
| `connect(start, end, label=None)` | Join two endpoints |
| `edit(id, label=None, **props)` | Merge properties. `None` removes one |
| `remove(id)` | Delete a node and its edges |
| `rename(id, new_id)` | Change an ID and its references |
| `disconnect(start, end, label=None)` | Delete an edge |
| `validate()`, `render(format)`, `save(path)` | Same as the functions above |
| `to_dict()`, `to_json(indent=None)` | Export the spec |
| `Diagram.from_dict(spec)`, `Diagram.from_json(text)`, `Diagram.load(path)` | Import a spec |

An edit that raises `ValueError`, such as removing an unknown ID, leaves the
diagram unchanged. The package ships type hints.
