# Describe a diagram in English

`plz prompt` turns a short request into a JSON spec. It runs offline, uses no
AI model and always gives the same spec for the same text.

```sh
plz prompt "9V battery in series with a 470 ohm resistor and a red LED"
plz prompt "flowchart: Draft -> Review -> Publish" -o review.svg
plz new tea --prompt "flowchart for making tea: boil water, steep, pour"
```

The first command prints the spec. `-o` draws it, choosing the format from the
file extension. `new --prompt` saves it so you can keep editing.

The [parser](../crates/python/src/prompt.rs) knows a fixed set of words. If it
meets a word it doesn't know, or a request it could read two ways, it stops
with a reason and exit code 2. The spec then goes through the usual checks, so
an LED with no resistor still reports `missing_current_limit`.

## Series circuits

Say `in series`, `series circuit`, or put arrows between parts. A battery with
one other part needs neither.

- `series circuit with a 9V battery, an open switch and two lamps`
- `9V battery -> 4.7k resistor -> 100uF capacitor`
- `a lamp connected to a 6V battery`

Parts are wired in the order you name them, starting from the first battery.
Extra batteries are added in the same direction, so their voltages add up.

## Parallel circuits

With `in parallel`, each part becomes its own branch across one battery.
`each with` adds the same series parts to every branch.

- `100 ohm and 220 ohm resistors in parallel with a 12V battery`
- `parallel circuit with a 9V battery, a 1k resistor and two lamps`
- `9V battery with two red LEDs in parallel, each with a 470 ohm resistor`
- `9V battery with three parallel branches, each with a 1k resistor and a lamp`

## Parts and values

| Part | Also accepted | Values |
| --- | --- | --- |
| battery | cell, supply, power supply, voltage source | V, Ah |
| resistor | | ohm, W |
| capacitor | | F, V (rating) |
| inductor | coil | H, ohm |
| switch | | open, closed |
| lamp | bulb, light bulb, light | V, W, ohm |
| LED | light emitting diode | color, V (forward), A |
| diode | | V (forward), A (rating) |
| ammeter | | none |

Put a value before its part, as in `9V battery`, or after it, as in
`resistor (470 ohm)` or `battery of 9V`. Units can be symbols or words, with
the prefixes p, n, u, m, k and M. `m` is milli and `M` is mega. A bare `10k`
means ohms. LED colors are red, orange, yellow, green, blue, violet, white,
infrared and ultraviolet.

## Flowcharts

Begin with `flowchart`, then list the steps after a colon or after
`with steps`.

- `flowchart: Draft -> Review -> Publish`
- `flowchart for onboarding with 3 steps: Sign up, Verify and Pay`
- `flowchart: boil water, then steep, then pour`

Use one separator throughout: arrows, commas, semicolons or new lines. `then`
also works, alone or with commas. In a plain comma list, the last `and`
separates two steps. With arrows or `then`, `and` stays inside the name.

Put double quotes around a name to keep it exactly as written, for example
`flowchart: "Pick, pack and ship" -> "Paid?"`.

Start and End are added for you. If the first step is Start or Begin, or the
last is End, Stop, Finish or Done, that step is used instead.

## What needs a JSON spec

- Series parts next to the battery combined with parallel branches
- Branches with different series parts, bridges, grounds and voltmeters
- Part names, labels, tolerances, and fractions such as `1/4 W`
- Decisions, yes/no branches and loops in flowcharts
- More than 50 parts or steps, or more than 4,000 characters
- Math diagrams and languages other than English (step names can use any language)

Write `1000`, not `1,000`, and `4.7k`, not `4k7`.
