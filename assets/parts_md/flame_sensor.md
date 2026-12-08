# Flame sensor

**What it is.** A small circuit board with an infrared (IR) photodiode on it. A photodiode is a tiny part that lets more current through when light hits it. A flame gives off a lot of infrared light that your eyes cannot see, so this part works like an "eye for fire". Think of night-vision goggles that only care about flames. The board has two outputs: **AO** (analog, a smooth level that follows how strong the infrared is) and **DO** (digital, a plain yes/no). A small screw trimmer decides where "yes" begins.

**What it's for.** Fire alarms, a "candle detected" lamp, a robot that drives towards a flame (a fire-fighting robot contest classic), or a stove-safety demo.

## How it works
- The photodiode sees infrared light. More light means a bigger signal.
- A chip on the board (a comparator) compares that signal with the level you set on the trimmer screw.
- **AO** shows the signal itself, as a voltage. It follows the flame intensity.
- **DO** is the comparator's answer. When the flame level passes the trimmer setting, DO goes **LOW** (0 V). Otherwise it stays **HIGH**.
- "LOW means yes" is called **active-low**. It feels backwards at first, so write it on a sticky note.

Example: you set the trimmer to 50 %. A candle far away gives 30 %, so DO stays HIGH (all clear). Move it closer until it reaches 60 %, and DO drops LOW (fire!).

## Pins and legs
- **VCC** (power in): connect to the Pi 3V3 pin.
- **GND** (ground): connect to a Pi GND pin.
- **DO (digital)** (output): goes LOW when a flame passes the threshold. Connect to a GPIO pin.
- **AO (analog)** (output): a voltage that follows the flame intensity. The Pi cannot read analog by itself, so connect it to an ADC such as `components/pcf8591` or `components/ads7830` (see `concepts/analog-inputs`). Optional.

## Wiring
- **Step 1:** `VCC -> 3V3` and `GND -> GND`.
- **Step 2:** `DO -> GPIO17`.
- **Step 3 (optional):** `AO ->` an ADC input.

```
3V3 -> VCC     GND -> GND     DO -> GPIO17
```

Power it from 3V3 so that DO swings between 0 V and 3.3 V, which is safe for a GPIO pin. See `concepts/3v3-vs-5v`.

## Example code
```python
from gpiozero import DigitalInputDevice   # a plain on/off input
f = DigitalInputDevice(17)                # DO is wired to GPIO17
# .value is 1 when the pin is HIGH, 0 when LOW. LOW means flame!
print("FIRE!" if not f.value else "all clear")
```
You should see `all clear` at the default level, and `FIRE!` after you raise the slider past the trimmer setting.

## In Circuitville
Raise the **Flame intensity** slider (0 to 100 %). The part's `threshold` parameter (0 to 100 %, default 50) is the trimmer: DO changes when the level passes it. AO follows the intensity.

## Common mistakes
- **Reading DO backwards.** The program says "fire" when all is clear. DO is active-LOW, so `0` means flame.
- **DO not connected.** The GPIO then floats and reads random values. See `concepts/floating-input`.
- **Powered from 5 V into a GPIO.** DO then swings to 5 V, too much for a 3.3 V pin. Use 3V3.
- **Threshold too high.** If it never triggers, lower the `threshold`.
- **Reading AO with a GPIO.** AO is analog, so you need an ADC.

## Safety and real-life notes
Real flame sensors also react to sunlight and some lamps, because they give off infrared too. A hobby flame sensor is a demo, **not** a certified fire alarm. Never rely on it to protect people or property.

## Try next
- Lower `threshold` to 20 and see how much earlier DO triggers.
- Light an LED when a flame is detected (`components/led` with a resistor).
- Add a buzzer so it beeps when DO goes LOW.
- Read AO through an ADC and print a flame percentage.
