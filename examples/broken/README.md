# Five broken circuits

Each file here is one of the [demo circuits](../demo) with a mistake an AI
agent often makes. `plzdiagram validate` rejects every one of them and says
where the mistake is and how to repair it. The `.issues.json` file next to each
circuit is the exact output, checked by `tests/test_broken.py`. That test also
applies the repair from the hint and renders the result.

| Circuit | Mistake | Issue (`code` at `path`) | Repair from the hint |
| --- | --- | --- | --- |
| [led_resistor](led_resistor.json) | Wires the LED's `positive` pin; LEDs have `anode` and `cathode` | `unknown_port` at `/edges/1/to` | Use `D1.anode` |
| [series_bulbs](series_bulbs.json) | Wires lamp `L2` but never declares it | `unknown_node` at `/edges/1/to` and `/edges/2/from` | Add `L2` to `/nodes` |
| [parallel_bulbs](parallel_bulbs.json) | Calls both lamps `L1` | `duplicate_id` at `/nodes/2/id` | Rename it `L2` and update its two wires |
| [meters](meters.json) | Puts the ammeter in parallel with the resistor | `not_in_series` at `/nodes/1` | Break the battery wire and put `A1` in it |
| [switch_capacitor](switch_capacitor.json) | Spells the type `capaciter` | `unknown_component` at `/nodes/3/type`, with "Did you mean 'capacitor'?" | Use `capacitor` |

Try one:

```sh
uv run plzdiagram validate examples/broken/led_resistor.json
```

After changing a message or hint, run
`UPDATE_GOLDEN=1 uv run python -m pytest tests/test_broken.py` and review the diff.
