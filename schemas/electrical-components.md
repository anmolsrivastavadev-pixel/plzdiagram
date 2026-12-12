# Electrical component reference

Generated from the [Rust catalog](../crates/domains/src/electrical/catalog.rs). See the [input guide](electrical.md) for units and wiring examples.

Each line in the pins column is a separate section. A measurement can cross between two pins in the same section. All properties are optional unless marked required.

| Node type | Pins | Properties and accepted values |
| --- | --- | --- |
| cell | pos, neg | `voltage_v` (number ≥ 0)<br>`internal_resistance_ohm` (number ≥ 0) |
| battery | pos, neg | `voltage_v` (number ≥ 0)<br>`cells` (integer ≥ 1)<br>`capacity_ah` (number > 0)<br>`internal_resistance_ohm` (number ≥ 0) |
| dc_voltage_source | pos, neg | `voltage_v` (number) |
| dc_current_source | pos, neg | `current_a` (number) |
| ac_voltage_source | pos, neg | `rms_v` (number ≥ 0)<br>`frequency_hz` (number > 0)<br>`phase_deg` (number)<br>`waveform` (sine, square, triangle, sawtooth) |
| ac_current_source | pos, neg | `rms_a` (number ≥ 0)<br>`frequency_hz` (number > 0)<br>`phase_deg` (number)<br>`waveform` (sine, square, triangle, sawtooth) |
| signal_generator | out, ref | `peak_to_peak_v` (number ≥ 0)<br>`offset_v` (number)<br>`frequency_hz` (number > 0)<br>`waveform` (sine, square, triangle, sawtooth) |
| solar_cell | pos, neg | `open_circuit_v` (number ≥ 0)<br>`short_circuit_a` (number ≥ 0) |
| ground | gnd | `symbol` (earth, chassis, signal) |
| junction, terminal, test_point | pin | None |
| resistor | a, b | `resistance_ohm` (number ≥ 0)<br>`power_w` (number > 0)<br>`tolerance` (0 to 1) |
| variable_resistor, rheostat | a, b | `resistance_ohm` (number ≥ 0)<br>`position` (0 to 1)<br>`power_w` (number > 0) |
| potentiometer | a, wiper, b | `resistance_ohm` (number ≥ 0)<br>`position` (0 to 1)<br>`taper` (linear, log) |
| thermistor | a, b | `resistance_ohm` (number ≥ 0)<br>`coefficient` (ntc, ptc)<br>`temperature_c` (number) |
| ldr | a, b | `resistance_ohm` (number ≥ 0)<br>`illuminance_lx` (number ≥ 0) |
| capacitor, variable_capacitor | a, b | `capacitance_f` (number > 0)<br>`rated_voltage_v` (number > 0)<br>`tolerance` (0 to 1) |
| polarized_capacitor | pos, neg | `capacitance_f` (number > 0)<br>`rated_voltage_v` (number > 0)<br>`tolerance` (0 to 1) |
| inductor, solenoid | a, b | `inductance_h` (number > 0)<br>`resistance_ohm` (number ≥ 0)<br>`tolerance` (0 to 1) |
| transformer | p1, p2<br>s1, s2 | `primary_turns` (integer ≥ 1)<br>`secondary_turns` (integer ≥ 1)<br>`coupling` (0 to 1) |
| crystal | a, b | `frequency_hz` (number > 0)<br>`load_capacitance_f` (number > 0) |
| microphone | pos, neg | `impedance_ohm` (number > 0) |
| switch | a, b | `state` (open, closed) |
| push_button | a, b | `normal` (open, closed)<br>`state` (open, closed) |
| spdt_switch | common, a, b | `position` (a, off, b) |
| dpdt_switch | common1, a1, b1<br>common2, a2, b2 | `position` (a, off, b) |
| relay | coil1, coil2<br>common, no, nc | `coil_voltage_v` (number > 0)<br>`state` (energized, released) |
| fuse | a, b | `rated_current_a` (number > 0)<br>`state` (intact, blown) |
| circuit_breaker | a, b | `rated_current_a` (number > 0)<br>`state` (open, closed, tripped) |
| lamp, heater | a, b | `voltage_v` (number ≥ 0)<br>`power_w` (number > 0)<br>`resistance_ohm` (number ≥ 0) |
| motor, generator | pos, neg | `voltage_v` (number ≥ 0)<br>`power_w` (number > 0)<br>`speed_rpm` (number ≥ 0)<br>`mode` (dc, ac) |
| buzzer, bell | pos, neg | `voltage_v` (number ≥ 0)<br>`frequency_hz` (number > 0) |
| speaker | pos, neg | `impedance_ohm` (number > 0)<br>`power_w` (number > 0) |
| diode, schottky_diode, photodiode | anode, cathode | `forward_voltage_v` (number ≥ 0)<br>`rated_current_a` (number > 0) |
| zener_diode | anode, cathode | `zener_voltage_v` (number > 0)<br>`power_w` (number > 0) |
| led | anode, cathode | `color` (red, orange, yellow, green, blue, violet, white, infrared, ultraviolet)<br>`forward_voltage_v` (number > 0)<br>`current_a` (number > 0) |
| npn, pnp | base, collector, emitter | `gain` (number > 0) |
| nmos, pmos | gate<br>drain, source | `threshold_v` (number)<br>`on_resistance_ohm` (number ≥ 0) |
| thyristor | gate<br>anode, cathode | `rated_current_a` (number > 0) |
| op_amp, comparator | non_inverting<br>inverting<br>out<br>vcc, vee | `gain` (number > 0) |
| voltage_regulator | in, out, gnd | `output_v` (number)<br>`rated_current_a` (number > 0) |
| and_gate, or_gate, xor_gate, nand_gate, nor_gate, xnor_gate | a<br>b<br>out | None |
| not_gate, buffer | in<br>out | None |
| ic | Declared in `pins` | `pins` **required** (list of pin names) |
| voltmeter | pos<br>neg | `across` **required** (ordered list of component IDs)<br>`mode` (dc, ac)<br>`range_v` (number > 0)<br>`reading_v` (number)<br>`input_resistance_ohm` (number > 0) |
| ohmmeter | pos<br>neg | `across` **required** (ordered list of component IDs)<br>`range_ohm` (number > 0)<br>`reading_ohm` (number ≥ 0) |
| oscilloscope | pos<br>neg | `across` **required** (ordered list of component IDs)<br>`volts_per_div` (number > 0)<br>`seconds_per_div` (number > 0) |
| ammeter, galvanometer | pos, neg | `mode` (dc, ac)<br>`range_a` (number > 0)<br>`reading_a` (number)<br>`internal_resistance_ohm` (number ≥ 0) |
| wattmeter | v_pos<br>v_neg<br>i_pos, i_neg | `across` **required** (ordered list of component IDs)<br>`range_w` (number > 0)<br>`reading_w` (number) |
