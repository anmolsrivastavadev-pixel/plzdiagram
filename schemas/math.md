# Math JSON inputs

Use `"domain": "math"` with the shared `0.1-draft` format. The first supported
diagram is a coordinate plane: labelled points joined by straight segments, with
axes and ticks added automatically.
[Try the example](../examples/math/triangle.json) with
`plzdiagram validate examples/math/triangle.json`. Success prints `[]`.

```json
{
  "domain": "math",
  "nodes": [
    {"id": "A", "type": "point", "props": {"x": 0, "y": 0}},
    {"id": "B", "type": "point", "label": "B(3, 4)", "props": {"x": 3, "y": 4}}
  ],
  "edges": [{"from": "A", "to": "B", "label": "5"}]
}
```

A `point` is the only node type. It needs a unique `id` of ASCII letters, digits,
underscores and hyphens, and both props:

| Prop | Value |
| --- | --- |
| `x` | number from -1000000000 to 1000000000, positive to the right |
| `y` | number from -1000000000 to 1000000000, positive upward |

The drawing shows `label`, or the `id` without one. Coordinates are not added to
labels. An edge is an undirected segment between two whole point IDs, with an
optional `label` such as a length. Labels are display text and are not checked
against the coordinates.

## Issues

| Code | Path | Cause |
| --- | --- | --- |
| `unknown_component` | `/nodes/<n>/type` | the type is not `point` |
| `missing_property` | `/nodes/<n>/props/x` | `x` or `y` is absent |
| `invalid_property` | `/nodes/<n>/props/x` | not a number, or out of range |
| `unknown_property` | `/nodes/<n>/props/<key>` | any other prop |
| `invalid_id` | `/nodes/<n>/id` | unsupported characters |
| `degenerate_segment` | `/edges/<n>/to` | both ends are at the same place |

The shared `duplicate_id`, `unknown_node` and `unknown_port` checks also apply.
`$defs.MathSpec` in the [input schema](spec.schema.json) covers types, props and
ranges. Rust also checks IDs, endpoints and segment length.

## Layout and drawing

`math::layout::layout` returns the shared 2D `ResolvedLayout`:

- Both axes use the same scale, so lengths and angles are true.
- Ticks are 40 drawing units apart. Their step is the smallest 1, 2 or 5 times a
  power of ten that covers the longer axis in at most 10 steps, from 0.000001.
  Points closer than that are drawn on top of each other.
- The axes cross at scene position `[0, 0]`. Scene y points down, so a point is at
  `[(x - x0) / step * 40, (y0 - y) / step * 40]`, where `x0, y0` is the crossing.
- The crossing is the origin whenever zero is in view. Zero is left out when it is
  further from the points than their own spread. That axis then crosses at the
  lowest tick, whose value is labelled.
- Each placement is the exact point (`min` equals `max`) and each route is its
  segment's two ends.

In the example the step is 1, so A(-2, -3) is at `[-80, 120]`, B(4, -3) at
`[160, 120]` and C(4, 5) at `[160, -200]`.

The SVG renderer places tick values, point labels and then segment labels, choosing
nearby positions clear of other text and lines. Very crowded drawings can still
overlap. Labels are one line. Drawing rejects a layout whose positions no longer
match the coordinates in its spec. Output is deterministic; the example's bytes are
kept at [triangle.svg](../examples/math/triangle.svg).

## Not supported yet

Function graphs, geometric constructions (circles, angles, polygons with fill),
infinite lines and rays, grid lines, chosen axis ranges or names, and 3D.
