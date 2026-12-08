# Optocoupler (PC817)

**What it is.** An LED and a light-sensitive transistor sealed together in one package. The LED shines on the transistor, and the two sides never touch electrically. It is like two people on opposite sides of a window passing messages by flashlight: the signal crosses, but no wire does. The gap is called **isolation** (up to 5 kV).

**What it's for.** Protecting your Pi. Use it to read a signal from a noisy or higher-voltage circuit (a doorbell, a motor supply, an alarm panel) without connecting the two grounds. It is also used to pass a signal to a separate power supply.

## How it works
- Current through the input LED makes it glow (about 5 mA is typical).
- The light turns on the output phototransistor, which acts as a switch between collector and emitter.
- More LED current means more output current, in proportion: output current ≈ **CTR** × LED current (CTR = current transfer ratio).

Worked example: GPIO at 3.3 V with a 330 Ω resistor. The LED drops about 1.2 V, so the resistor sees 3.3 − 1.2 = 2.1 V, giving 2.1 ÷ 330 ≈ **6.4 mA**. With CTR 100 % the output can pass up to about 6.4 mA. A 10 kΩ pull-up needs only 0.33 mA, so the output is switched hard on.

## Pins and legs
- **LED + (1), anode:** current enters here. Connect to a GPIO through a resistor.
- **LED − (2), cathode:** connect to GND (the input side's ground).
- **Emitter (3):** connect to GND of the output side.
- **Collector (4):** the output. Pull it up to 3.3 V with 10 kΩ and read it with a GPIO.

## Wiring
- **Step 1:** GPIO17 → 330 Ω → pin 1; pin 2 → GND. The resistor protects the LED (`concepts/current-limiting`).
- **Step 2:** Pin 3 (emitter) → GND.
- **Step 3:** Pin 4 (collector) → GPIO27 *and* → 10 kΩ → 3.3 V (pull-up, see `concepts/floating-input`).

```
GPIO17 -> 330 ohm -> LED+ ... LED- -> GND
3V3 -> 10 kohm -> Collector -> GPIO27 ... Emitter -> GND
```
The output is **inverted**: LED on reads LOW.

## Example code
```python
from gpiozero import DigitalInputDevice, OutputDevice
led_side = OutputDevice(17)                  # drives the optocoupler's LED
out = DigitalInputDevice(27, pull_up=None)   # external 10k pull-up is used
led_side.on()                                # LED glows, output transistor closes
print(out.value)                             # 0: output pulled LOW
```
You should see `0` printed. After `led_side.off()` it reads `1`.

## In Circuitville
- The output is a switch that closes above about 0.5 mA of LED current (**ctr** 100 %, editable).
- The two sides never touch: an isolated 24 V circuit on the output does not disturb the Pi side.
- Events: `opto_led_dim` (under 1 mA), `opto_led_overcurrent` (over 50 mA), `opto_ctr_limit` (output wants more than CTR × LED current), `opto_output_overcurrent` (50 mA).
- Speed (about 20 µs) is not modelled.

## Common mistakes
- **LED side with no resistor:** `opto_led_overcurrent`. Always add 330 Ω.
- **Anode and cathode swapped:** nothing happens.
- **No pull-up on the collector:** the input floats and reads random values.
- **Reading it the wrong way round:** output is LOW when the LED is on.
- **Joining the two grounds:** this defeats the isolation.

## Safety and real-life notes
- Do not use this to build mains circuits yourself; the 5 kV rating belongs to the part, not to your breadboard.
- Real CTR varies from 50 % to 600 % and falls with age.
- It is slow (tens of microseconds), so unsuitable for fast signals.

## Try next
- Raise the LED resistor to 4.7 kΩ and watch `opto_led_dim`.
- Reduce **ctr** to 20 % and see `opto_ctr_limit` with a heavier load.
- Make the output side a separate 5 V circuit.
- Use it to read a button from a different supply.

## Key words
- **Isolation:** no electrical connection between two circuits.
- **CTR:** output current divided by LED current.
- **Pull-up:** a resistor holding a line HIGH by default.
