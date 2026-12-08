# P-MOSFET (IRF9540, high-side switch)

**What it is.** A big electronic switch that is controlled by voltage rather than current. A *MOSFET* is like a gate valve with a lever you push with an electric field: almost no current flows into the control pin. This one is **P-channel** (-100 V, 19 A), which means it switches the **positive** side of a load. It is the mirror image of an N-MOSFET (an N-channel MOSFET).

**What it's for.** A "high-side switch": the load keeps its ground connection and the transistor cuts the + wire. This is handy for 12 V lamps, motors, or any load whose ground must stay connected, and for switching a whole module's power on and off. See `concepts/transistors-basics`.

## How it works
- The three legs are **Source**, **Drain** and **Gate**.
- The source connects to the supply. The drain goes to the load.
- The key number is **Vsg**, the voltage from source down to gate. If the gate sits at the source voltage, Vsg is 0 and the switch is **off**.
- Pulling the gate about **10 V below** the source switches it fully **on**. With a 12 V supply that means taking the gate to about 2 V or less (0 V is perfect).

Worked example: 12 V supply, gate at 0 V gives Vsg = 12 V, fully on with a tiny resistance of 0.117 Ω. A 1 A load wastes only 1 × 1 × 0.117 ≈ 0.12 W as heat. Gate at 12 V gives Vsg = 0, so off.

## Pins and legs
- **Gate (g):** the control input. Pull it low to turn on; tie it to the source (through a pull-up resistor) to turn off. Almost no current flows here.
- **Source (+) (s):** connect to the positive supply. Current flows in here.
- **Drain (d):** connect to the + side of the load. Current flows out here to the load.

## Wiring
- **Step 1:** Source to +12 V.
- **Step 2:** Drain to the load, and load to GND.
- **Step 3:** Add a pull-up (about 10 kΩ) from gate to source, so that by default the switch is off.
- **Step 4:** Drive the gate with a small NPN transistor (`components/npn_2n3904`) or N-MOSFET from the Pi. The NPN's collector goes to the gate, its emitter to GND, and its base to a GPIO via 1 kΩ.
- A Pi pin directly on the gate cannot turn it off from a 12 V source.

```
+12V -> Source ; Drain -> load -> GND
Gate -> 10k pull-up to +12V ; Gate -> NPN collector (emitter GND, base <- GPIO17 via 1 kohm)
```

## Example code
```python
from gpiozero import OutputDevice
sw = OutputDevice(17)     # drives an NPN that pulls the P-MOSFET gate low
sw.on()                   # NPN on, gate pulled low, load powered
```
You should see the load switch on when `sw.on()` runs and off with `sw.off()`.

## In Circuitville
- Rds(on) depends on Vsg: off below 3 V, about 10 Ω at 5 V, 0.117 Ω at 10 V.
- A GPIO directly on the gate cannot turn it off from a 12 V source (Vsg stays above 3 V): Circuitville reports `pmos_cannot_turn_off`.
- Also `mosfet_hot`, `mosfet_overcurrent`, `mosfet_gate_floating`.
- The body diode conducts from drain to source.

## Common mistakes
- **Always on:** a 3.3 V pin straight on the gate leaves Vsg above 3 V (`pmos_cannot_turn_off`). Use an NPN driver.
- **Gate left unconnected:** `mosfet_gate_floating`. Add the pull-up.
- **Source and drain swapped:** the body diode conducts the wrong way.
- **Warm FET:** `mosfet_hot`; the supply is too low to turn it fully on (see Vsg).
- **No common GND** between Pi and supply.

## Safety and real-life notes
- Real MOSFETs have a maximum gate voltage (about ±20 V); do not exceed it.
- They are damaged by static; handle gently.
- Add a flyback diode (`components/schottky_1n5819`) across motors and coils.

## Try next
- Switch a 12 V lamp or fan with the Pi.
- Remove the pull-up and watch `mosfet_gate_floating`.
- Lower the supply to 5 V and see how the resistance changes.
- Read about MOSFETs in `concepts/transistors-basics`.

## Key words
- **Vsg:** source-to-gate voltage.
- **Rds(on):** resistance of the switch when on.
- **High-side:** switching the + wire, not the ground.
