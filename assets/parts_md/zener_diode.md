# Zener diode

**What it is.** A diode designed to conduct **backwards** above a set voltage (5.1 V for a BZX55-C5V1). Wired in reverse with a resistor, it holds that voltage steady: a mini voltage reference, a clamp for an overvoltage, or a 5 V to 3.3 V signal protector. Think of a pressure-relief valve: it does nothing until the pressure reaches its limit, then it lets the excess escape.

**What it's for.** Making a steady voltage from a bigger one, protecting an input from spikes, a simple "over-voltage" clamp, understanding how regulators work.

## How it works
An ordinary diode (`components/diode`) lets current through in one direction only. A zener behaves the same way going *forward*, dropping about 0.7 V. But in *reverse*, once the voltage reaches its **Zener voltage** (`vz`), it suddenly conducts and refuses to let the voltage climb much higher.

If you feed it through a series resistor, the resistor absorbs the difference. Always use the resistor, or the current is unlimited and the zener burns out.

The resistor value: **R = (Vsupply - Vz) / I**.

Worked example: 9 V supply, 5.1 V zener, you want about 8 mA. R = (9 - 5.1) / 0.008 = 487 Ω; use **470 Ω**. Power in the zener is 5.1 V x 8 mA = about 41 mW, safe for a 0.5 W part. See `concepts/ohms-law` and `concepts/current-limiting`.

## Pins and legs
- **+ anode**: connect toward ground in the reverse (regulator) arrangement.
- **− cathode** (stripe): connects to the series resistor and the output. The protected voltage is taken here.

Normal diode direction (forward): current flows from anode to cathode. In a zener regulator it is the opposite: the zener is "backwards", with the stripe towards the positive supply.

## Wiring
- **Step 1:** Series resistor from the supply to the **cathode** (stripe).
- **Step 2:** Anode to GND.
- **Step 3:** Take the protected voltage from the cathode.

`9 V -> 470 ohm -> cathode (output) ... anode -> GND`

## Example code
There is no Python here: the zener works by itself in the circuit.
```python
# 9 V -> 470 ohm -> cathode ; anode -> GND  => about 5.1 V at the cathode
# a resistor value: R = (Vsupply - Vz) / I
```

## In Circuitville
Forward: 0.7 V diode. Reverse: a second diode that starts conducting at `vz` (parameter 2.4-24 V, default 5.1) with about 8 Ω of slope, so the voltage rises slightly with current. `zener_overpower` fires when the power in breakdown exceeds `watts` (0.5 W; 1.3 W for a 1N47xx). Temperature drift and noise are ignored.

## Common mistakes
- **No series resistor.** Huge current and `zener_overpower`.
- **Zener the wrong way round.** It acts like an ordinary diode and the output sits at only about 0.7 V.
- **Supply below Vz.** The zener never breaks down, so no regulation.
- **Resistor too large.** Not enough current to keep the zener in breakdown, and the voltage falls.
- **Expecting a heavy load.** A zener regulator only supports small currents.

## Safety and real-life notes
A zener gets hot as it dissipates the power. Keep P = Vz x I under the rating. Voltage varies a little with temperature and current. For anything bigger, use a proper regulator (`components/lm7805`). As a 5 V to 3.3 V protector, use a zener with Vz of about 3.3 V plus a series resistor.

## Try next
- Build the 9 V to 5.1 V circuit and measure the output with a `components/voltmeter`.
- Change `vz` to 3.3 V.
- Increase the load and see the voltage sag.
- Choose a resistor so the zener runs at 5 mA.
