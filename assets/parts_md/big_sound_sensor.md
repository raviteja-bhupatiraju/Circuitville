# Sound sensor (large module)

**What it is.** A microphone on a small board. It listens and tells you how **loud** it is. **AO** (analog output) follows the loudness as a smoothly changing voltage, and **DO** (digital output) goes **HIGH** when the loudness passes a threshold you set with the little screw (trimmer). Think of it as an ear plus a "that's too loud!" alarm. The small 3-pin *Sound sensor* has only the digital output (`components/sound_sensor`).

**What it's for.** Clap switches, noise alarms, "talking" lights, sound-level meters.

## How it works
- The microphone turns air vibrations into a tiny voltage.
- An amplifier makes it bigger and AO follows it: louder means a higher voltage.
- A comparator checks AO against the threshold set by the trimmer. When the sound is louder than the threshold, DO switches to HIGH.
- **Worked example:** threshold at 50 %. A quiet room at 10 % keeps DO LOW. A clap at 80 % pushes DO HIGH until it fades.
- The Pi cannot read AO directly; it needs an ADC (`concepts/analog-inputs`). DO can go straight to a GPIO (`concepts/digital-sensors`).

## Pins and legs
- **VCC**: power, from 3V3.
- **AO (analog)**: analog loudness voltage. Optional; to an ADC channel.
- **DO (digital)**: HIGH when louder than the threshold. Optional; to a GPIO.
- **GND**: ground.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `DO -> GPIO17`.
- **Step 3 (optional):** `AO -> ADC channel` for the exact level.
- Schematic: `3V3 -> VCC, GND -> GND, DO -> GPIO17`.
- Power it from 3V3 so DO never exceeds the Pi's 3.3 V limit (`concepts/3v3-vs-5v`).

## Example code
```python
from gpiozero import DigitalInputDevice
s = DigitalInputDevice(17)                   # DO is wired to GPIO17
s.when_activated = lambda: print("loud!")    # runs when DO goes HIGH
```
Raise the **Loudness** slider above the threshold and "loud!" is printed.

## In Circuitville
- Raise the **Loudness** slider (0-100 %, default 10).
- Parameter `threshold` is the trimmer setting (0-100 %): DO changes when the level passes it.
- AO follows the loudness.

## Common mistakes
- **DO never fires.** The threshold is higher than the sound. Fix: lower `threshold` (turn the trimmer).
- **DO always on.** The threshold is too low. Fix: raise it.
- **Reading AO with a GPIO pin.** You only see HIGH or LOW. Fix: use an ADC.
- **Powering from 5 V and wiring DO to a GPIO.** DO can reach 5 V and damage the pin. Fix: use 3V3.
- **No common GND.** Fix: join the GNDs.

## Safety and real-life notes
- Real modules are noisy; clap detectors often need a debounce or a short wait (`concepts/debouncing`).
- Microphones also pick up wind and vibration on the table.
- The module measures loudness, not what is said.

## Try next
- Light an LED when "loud!" is printed (`components/led`).
- Change `threshold` and find the level that triggers.
- Count claps: only count when DO goes HIGH, with a short sleep between.
- Read AO through an ADC to build a level meter (`components/led_bar`).
