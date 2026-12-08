# N-MOSFET (IRF520)

**What it is.** A classic power **MOSFET** (100 V, 9.2 A) found on many "MOSFET driver modules". A MOSFET is a switch controlled by voltage on its **gate**, like a tap with an electric handle. This one is **not logic-level**: it is only fully on with about **10 V** on the gate. A 3.3 V GPIO opens it barely a little and a 5 V pin only about half way. This page is a lesson in reading datasheets: "can handle 9.2 A" does not mean "works from a Pi".

**What it's for.**
- Switching 12 V loads (pumps, fans, LED strips) when you *do* have a 10-12 V gate drive.
- Learning why "logic-level" matters, by comparing it with the `components/nmos_irlz44n`.

## How it works
When the gate voltage is above the threshold, a channel opens between drain and source. The on-resistance **Rds(on)** is the "leftover" resistance of that open switch; the lower, the better. Rds(on) depends heavily on the gate voltage. For the IRF520 (from the datasheet curve):
- 3.3 V gate: about **400 Ω** (almost closed).
- 5 V gate: about **1.5 Ω**.
- 10 V gate: about **0.27 Ω** (fully on).

Worked example with a 12 V, 12 Ω load (1 A when fully on):
- At 3.3 V gate: current = 12 V / (12 + 400) ≈ **30 mA**. The load barely runs.
- At 5 V gate: current ≈ 12 / 13.5 ≈ 0.9 A, but the MOSFET dissipates 0.9² × 1.5 ≈ 1.2 W.
- At 10 V gate: current ≈ 12 / 12.27 ≈ 0.98 A, and heat is about 0.26 W. 

For basic ideas see `concepts/transistors-basics`.

## Pins and legs
- **Gate (g)**: control input. It needs about 10 V to turn fully on. Takes no DC current.
- **Drain (d)**: connect to the load's negative side. Current flows in here.
- **Source (s)**: connect to GND. Current flows out here.

## Wiring
- **Step 1:** Source to GND.
- **Step 2:** load between the supply (for example 12 V) and Drain.
- **Step 3:** drive the Gate from about 10 V. To use it from a Pi, a small transistor (`components/npn_2n2222`) pulls the gate up to a 10-12 V rail when the GPIO says so. Or use the `components/nmos_irlz44n` instead.
- **Step 4:** put 10 kΩ from Gate to Source so it stays off when nothing drives it.

```
12V -> load -> Drain ... Source -> GND     gate: driven to ~10 V by a transistor
```

## Example code
```python
from gpiozero import OutputDevice
pump = OutputDevice(17)     # only works well if the gate really sees ~10 V
pump.on()                   # gate HIGH (3.3 V from a Pi pin is NOT enough on its own)
```

## In Circuitville
Rds(on) from the datasheet curve: about 400 Ω at 3.3 V (a 12 V load gets only some 30 mA), 1.5 Ω at 5 V, 0.27 Ω at 10 V. Circuitville raises `mosfet_gate_drive_low` when the gate is too low for the load and `mosfet_hot` when the heat exceeds about 2 W (no heatsink). Also `mosfet_overcurrent`, `mosfet_gate_floating`.

## Common mistakes
- **Load hardly runs from a Pi pin.** The gate is only 3.3 V. Use a 10-12 V gate drive or the IRLZ44N.
- **`mosfet_gate_drive_low` warning.** Same cause: the gate is too low for the load.
- **`mosfet_hot` warning.** At 5 V on the gate Rds(on) is 1.5 Ω; a big load heats it. Drive the gate harder.
- **`mosfet_gate_floating`.** Nothing drives the gate. Add a 10 kΩ gate-to-source resistor.
- **Source not on GND.** The load never gets a return path.

## Safety and real-life notes
- 12 V modules with an IRF520 often claim to work from 3.3 V. They do not at full current, and they overheat.
- Without a heatsink, anything above about 2 W is too hot to touch.
- With inductive loads (motors, solenoids) add a flyback diode (`components/diode`).
- Never connect a 12 V source to a Pi pin.

## Try next
- Drive the gate from 3.3 V with a 12 V lamp and see how dim it is.
- Drive the same gate from a 5 V rail and compare.
- Drive it from a 10 V rail and compare again.
- Replace the IRF520 with the IRLZ44N and see the difference at 3.3 V.
