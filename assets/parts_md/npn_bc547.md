# NPN transistor (BC547)

**What it is.** A small electronic switch, like a tap where a gentle touch on the handle controls a bigger flow. A tiny current into the **base** lets up to 100 mA flow from **collector** to **emitter**. The BC547 is the European small-signal NPN with a high gain of around 200 (110-800 in real parts). It works like a 2N3904 or 2N2222 for switching.

**What it's for.** Lighting LEDs from a GPIO pin, driving a buzzer, switching a relay module's input, or boosting a weak signal. It lets a 3.3 V pin that can only supply a few milliamps control something hungrier on its own supply. Read `concepts/transistor-switch` first if transistors are new.

## How it works
- The base-emitter side is like a diode that starts conducting at about **0.7 V**.
- Base current flowing in opens the collector-emitter path.
- The **gain** (β) says how many times bigger the load current can be than the base current. Here β = 200.

Worked example: GPIO at 3.3 V, 1 kΩ base resistor. The resistor sees 3.3 − 0.7 = 2.6 V, so base current = 2.6 mA. With β = 200 the transistor could pass up to 520 mA, but this part is rated for only 100 mA, so 100 mA is the real ceiling. A 20 mA buzzer needs only 0.1 mA of base current: plenty.

## Pins and legs
- **Base (b):** control input. Connect to a GPIO through a 1 kΩ resistor. Current flows in.
- **Collector (c):** connect to the bottom of the load. Current flows in from the load.
- **Emitter (e):** connect to GND. Current flows out to ground.

With the flat side facing you and legs down, the BC547 order is **C, B, E** left to right.

## Wiring
- **Step 1:** Emitter to GND.
- **Step 2:** Load between the supply (+) and the collector.
- **Step 3:** GPIO17 to the base through 1 kΩ (this limits base current, see `concepts/current-limiting`).
- **Step 4:** Make sure the load supply's GND is joined to the Pi's GND.

```
GPIO17 -> 1 kohm -> Base
+5V -> buzzer -> Collector ... Emitter -> GND
```

## Example code
```python
from gpiozero import OutputDevice
buzzer_driver = OutputDevice(17)   # GPIO17 feeds the base through 1 kohm
buzzer_driver.on()                 # transistor on: the buzzer sounds
```
You should see the load turn on. Use `buzzer_driver.off()` to stop it.

## In Circuitville
- Same model as the other NPNs: 0.7 V base-emitter diode, switch on from about 0.2 mA of base current.
- Parameter **beta** defaults to 200 (editable).
- `bjt_not_saturated` fires when the load wants more than β × base current; `bjt_overcurrent` fires above 100 mA.
- Inductive loads (relays, motors) need a flyback diode.

## Common mistakes
- **Nothing happens:** emitter not on GND, or common ground missing.
- **Legs swapped (E and C):** the BC547 pinout differs from some other transistors. Check it.
- **No base resistor:** too much current from the GPIO.
- **Load over 100 mA:** you get `bjt_overcurrent`. Pick a bigger transistor like `components/npn_tip120`.
- **Relay with no flyback diode:** spikes can kill the transistor.

## Safety and real-life notes
- Real BC547 gain ranges widely. Choose a base resistor that gives plenty of spare current.
- The part is for small loads. If it feels hot, it is overloaded.

## Try next
- Raise the base resistor to 47 kΩ and watch `bjt_not_saturated` appear for a heavier load.
- Use it to drive a `components/buzzer_active`.
- Compare behaviour with `components/npn_2n3904` (lower gain, 200 mA).

## Key words
- **Gain (β):** load current ÷ base current.
- **Small-signal:** meant for low-power jobs.
- **Common ground:** all supplies share one GND.
