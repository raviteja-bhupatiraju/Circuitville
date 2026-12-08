# LED (Light Emitting Diode)

**What it is.** A tiny light that glows when electricity flows through it, in **one direction only**. A **diode** is a one-way street for current, and an LED is a diode that makes light. The longer leg / flat-side-free pin is the **anode (+)**; current goes in there and leaves at the **cathode (−)**. Think of a one-way turnstile that lights up when someone walks through it.

**What it's for.**
- Status lights, blinking, signalling.
- The classic "is my code running?" proof.
- Warning lamps, indicator lights, simple displays.

## How it works
An LED has a fixed **forward voltage** (Vf): the voltage it "eats" when it is on. A red LED is about 2 V; blue and white are about 3 V. It is not like a normal resistor: once the voltage passes Vf, the current can rise very quickly, and the LED would happily pull so much that it burns out. So you always put a **resistor in series** to limit the current (see `concepts/current-limiting` and `concepts/ohms-law`).

Worked example, red LED from a 3.3 V GPIO pin with a 330 Ω resistor:
- The resistor must absorb the leftover voltage: 3.3 V − 2 V = 1.3 V.
- Current = 1.3 V / 330 Ω ≈ **4 mA**. A clear, safe glow.

With a 220 Ω resistor the current is about 6 mA, a bit brighter. A GPIO pin can supply about 16 mA and a typical LED is rated about 20 mA, so both are well inside the limits.

## Pins and legs
- **+ anode**: the positive side, the **longer leg** on a real LED. Connect it towards the GPIO (through the resistor). Current flows in here.
- **− cathode**: the negative side, the shorter leg (next to the flat edge on the case). Connect it to GND. Current leaves here.

## Wiring
- **Step 1:** GPIO17 to one end of a 330 Ω resistor (`components/resistor`).
- **Step 2:** the other end of the resistor to the LED **anode**.
- **Step 3:** the LED **cathode** to a Pi GND pin.

```
GPIO17 -> 330 ohm -> LED anode ... cathode -> GND
```

The resistor can sit on either side of the LED; what matters is that it is in series.

## Example code
```python
from gpiozero import LED
from time import sleep

led = LED(17)          # the LED chain is wired to GPIO17
while True:
    led.on(); sleep(1)     # pin HIGH: LED glows for one second
    led.off(); sleep(1)    # pin LOW: LED dark for one second
```
You should see the LED blink once a second.

## In Circuitville
- **color**: red, yellow, green, blue or white. It changes the glow colour and the forward voltage (blue and white need about 3 V).
- **max_ma**: the rated continuous current in mA (default 20). If the current goes above it, the LED **burns out** and stays dark until you reset it.

Try `PWMLED` and `led.value = 0.2` to dim it (see `concepts/pwm`).

## Common mistakes
- **No resistor.** The LED would try to draw hundreds of milliamps; the pin can supply ~16 mA and the LED is rated ~20 mA. In Circuitville the LED *burns out* and stays dark until you reset it. See `concepts/current-limiting`.
- **Backwards LED.** Nothing happens (but nothing breaks). Swap the two legs.
- **Wrong resistor value.** Too large (like 100 kΩ) and the LED is almost invisible; too small and it burns out.
- **Blue or white LED will not light from 3.3 V** with a big resistor: Vf is about 3 V, almost all of the supply. Use a small resistor or a 5 V source.
- **Forgot GND.** The cathode must go back to a Pi GND pin.

## Safety and real-life notes
- Real LEDs are cheap but die instantly with too much current. Always use a resistor.
- Pi GPIO pins are 3.3 V only. For bright LEDs or many LEDs, use a transistor (`components/npn_2n2222`) so the pin only has to supply a small current.
- High-power LEDs (1 W and up) need real drivers and heatsinks, not just a resistor.

## Try next
- Change the **color** parameter and see how the glow changes.
- Change the resistor from 330 Ω to 1 kΩ and see the LED dim.
- Use `PWMLED` and `led.value = 0.2` to fade it.
- Remove the resistor on purpose to see the burn-out warning, then reset it.
