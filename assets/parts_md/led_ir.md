# Infrared LED (940 nm)

**What it is.** A LED that glows in **infrared**: light with a wavelength of 940 nm, just past red, that is invisible to us but seen by a phone camera and by IR receivers. Think of the little LED on the front of a TV remote. Its forward voltage is about 1.2 V (a red LED needs about 2 V). Used in remote controls, night-vision lights and obstacle sensors. Pair it with an IR receiver.

**What it's for.**
- Building a remote-control transmitter.
- Lighting a dark scene for an infrared camera.
- An obstacle or line sensor: an IR LED plus a receiver facing the same way.

## How it works
It behaves like any LED (see `components/led`): current flows from anode to cathode, and the LED lights. Forward voltage Vf is the voltage the LED "eats". Here it is about 1.2 V. Whatever is left of the supply must be absorbed by a series resistor (see `concepts/current-limiting`).

Worked example, 3.3 V GPIO and a 100 Ω resistor:
- Voltage across the resistor: 3.3 V − 1.2 V = 2.1 V.
- Current = 2.1 V / 100 Ω = **21 mA**, about the typical 20 mA target.

Note that 21 mA is a bit above what a GPIO pin should supply (about 16 mA). A larger resistor, such as 150 Ω (14 mA), is gentler on the pin.

## Pins and legs
- **+ anode**: the positive leg (longer leg on a real LED). Connect to the resistor, then the GPIO. Current flows in here.
- **− cathode**: the negative leg. Connect to GND. Current leaves here.

## Wiring
- **Step 1:** GPIO17 to a 100 Ω resistor (`components/resistor`).
- **Step 2:** the resistor to the IR LED anode.
- **Step 3:** cathode to GND.

```
GPIO17 -> 100 ohm -> IR LED anode ... cathode -> GND
```

Do not connect it without a resistor.

## Example code
```python
from gpiozero import LED
ir = LED(17)          # 100 ohm resistor in series
ir.on()               # shines IR light you cannot see
```
You will see only a faint glow on the canvas and the label "IR on (invisible)".

## In Circuitville
Same electrical model and burn-out rule as the visible LED, with Vf 1.2 V and a 50 mA default rating (editable with the **max_ma** parameter; small 5 mm IR LEDs are rated 50-100 mA). The canvas shows only a faint glow and the label says "IR on (invisible)". It does not yet transmit codes to `ir_receiver`: use the `ir_remote` part for remote-control signals.

## Common mistakes
- **No resistor.** The LED draws too much current and burns out (in Circuitville it stays dark until reset).
- **Backwards LED.** Nothing happens. Swap the legs.
- **Expecting to see light.** IR is invisible. Look at it with a phone camera on a real device.
- **Expecting it to talk to `ir_receiver`** in Circuitville. It does not transmit codes yet.
- **Resistor far too large** (like 10 kΩ): the beam is tiny and the range is short.

## Safety and real-life notes
- IR light is invisible, so you cannot tell if it is bright. A very powerful IR LED can still hurt eyes; do not stare into one at close range.
- Remote controls pulse the LED at about 38 kHz, so they can use much higher peak current than a steady 20 mA.
- To drive more than a few mA, use a transistor (`components/npn_2n2222`).

## Try next
- Make the IR LED blink once a second.
- Add a second resistor value and see the glow change.
- Pair it with `components/ir_receiver` to see the idea of a remote (use `ir_remote` for real codes).
- Compare it with a visible LED by changing `max_ma` and the resistor.
