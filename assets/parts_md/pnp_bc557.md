# PNP transistor (BC557)

**What it is.** The small-signal PNP partner of the BC547 (100 mA, gain ~200). A PNP is the mirror of an NPN: the emitter goes to the positive supply and the transistor turns **on when the base is pulled LOW**. Imagine a tap that opens when you pull the handle down instead of pushing it up.

**What it's for.** High-side switching (cutting the + wire to a small load), powering a sensor only when needed, and level-shifting tricks. For loads above 100 mA see `components/pnp_2n2907` (600 mA). Background reading: `concepts/transistors-basics`.

## How it works
- The emitter-base junction is a diode of about **0.7 V**.
- When the base is 0.7 V or more below the emitter, a small current flows *out* of the base and the emitter-to-collector path closes.
- Base at the same voltage as the emitter: no current, switch off.
- Gain β = 200: load current can be up to 200 × base current, limited to 100 mA by the part.

Worked example: emitter at 3.3 V, GPIO LOW, 1 kΩ in the base. Base current = (3.3 − 0.7) ÷ 1000 = **2.6 mA**. That is far more than the 0.1 mA a 20 mA load needs, so the transistor is well saturated.

## Pins and legs
- **Emitter (+) (e):** connect to the positive supply. Current enters here.
- **Base (b):** control input. GPIO through 1 kΩ. LOW = on.
- **Collector (c):** connect to the load; the load's other end goes to GND.

Pinout (flat side to you): **C, B, E**.

## Wiring
- **Step 1:** Emitter to +3.3 V.
- **Step 2:** Collector to the load (LED with its own 330 Ω resistor), load to GND.
- **Step 3:** GPIO17 to the base via 1 kΩ.
- **Step 4:** Join grounds if the load has its own supply.

```
3V3 -> Emitter ; Collector -> 330 ohm -> LED -> GND
GPIO17 -> 1 kohm -> Base
```

## Example code
```python
from gpiozero import OutputDevice
sw = OutputDevice(17, active_high=False)   # LOW means on for a PNP
sw.on()      # pin goes LOW: load powered
```
You should see the load switch on. `sw.off()` raises the pin to HIGH and turns it off.

## In Circuitville
- Parameter **beta** defaults to 200.
- Same mirrored model as the 2N2907: 0.7 V emitter-base diode, closes from 0.2 mA of base current.
- `pnp_cannot_turn_off` warns when a HIGH GPIO cannot switch it off because the emitter is above 3.3 V.
- `bjt_overcurrent` above 100 mA.

## Common mistakes
- **Backwards logic:** it turns on when the pin is LOW.
- **Always on:** emitter on 5 V, pin only 3.3 V HIGH (`pnp_cannot_turn_off`, see `concepts/3v3-vs-5v`).
- **Pinout confusion:** C, B, E from the flat side; check the datasheet.
- **No base resistor.**
- **Over 100 mA:** `bjt_overcurrent`.

## Safety and real-life notes
- Never exceed 100 mA; the part warms up.
- Add a flyback diode across relays or motors.
- Real gain varies, so use a generous base current.

## Try next
- Light an LED with the pin LOW.
- Make a simple 3.3 V sensor switched on only during a reading.
- Raise the emitter to 5 V and see `pnp_cannot_turn_off`.
- Drive it from a button wired to GND on the base.

## Key words
- **PNP:** transistor that turns on with a LOW base.
- **High-side:** the + side of the load.
