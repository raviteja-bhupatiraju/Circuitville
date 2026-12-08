# Vibration sensor (SW-420)

**What it is.** A spring-type vibration switch on a board with a comparator and a trimmer to set the sensitivity. Inside is a tiny spring with a pin through its middle; shake it and the spring touches the pin. Think of a motion-sensitive car alarm.

**What it's for.** Knock detectors, an alarm that notices when its box is moved or hit, a washing-machine "finished" detector, an earthquake toy.

## How it works
- **Step 1:** The spring switch opens and closes when vibrated, making a noisy on/off signal.
- **Step 2:** The comparator (LM393) compares the strength of the vibration against a limit you set with the trimmer (see `concepts/digital-sensors`).
- **Step 3:** If the vibration is stronger than the limit, OUT goes HIGH. Otherwise it is LOW.

So OUT tells you "shaken" or "calm", not how hard or in which direction. For that, use an accelerometer like `components/adxl345_accelerometer`.

The module drives OUT actively, so no pull resistor is needed. The trimmer is the `threshold` parameter (0-100 %, default 50).

## Pins and legs
- **VCC**: power. Connect to 3V3.
- **OUT**: HIGH while the vibration is at least the threshold. Data flows from the sensor to the Pi. Connect to a GPIO.
- **GND**: ground.

## Wiring
- **Step 1:** VCC to 3V3, GND to GND.
- **Step 2:** OUT to GPIO17.

`3V3 -> VCC`, `OUT -> GPIO17`, `GND -> GND`

## Example code
```python
from gpiozero import DigitalInputDevice

# pull_up=None: the module drives OUT itself; active_state=True: HIGH means "vibration"
shake = DigitalInputDevice(17, pull_up=None, active_state=True)
shake.when_activated = lambda: print('vibration!')    # runs when OUT goes HIGH
```
Raise the **Vibration** slider above the threshold: "vibration!" appears.

## In Circuitville
Move the **Vibration** slider: OUT is HIGH while the vibration is at least the trimmer setting (`threshold`, 0-100 %, default 50) and LOW at rest. Some boards use the opposite polarity; this one is active HIGH. The module outputs VCC, so power it from 3V3 to be safe for the GPIO.

## Common mistakes
- **Always HIGH or never triggers.** The threshold is too low or too high. Adjust it.
- **Logic seems backwards.** Some boards are active LOW. This one is active HIGH; use `active_state=True`.
- **Powered from 5 V and wired to a GPIO.** OUT then outputs 5 V, too much for a Pi pin (`concepts/3v3-vs-5v`).
- **Many triggers from one knock.** The spring rattles. Use `bounce_time` or wait a moment before checking again.
- **No common GND.**

## Safety and real-life notes
Real modules are sensitive and mounted on rigid surfaces work best. They also react to motors and fans nearby, so false alarms are common.

## Try next
- Print "vibration!" on each trigger.
- Light an LED for two seconds after a knock.
- Count the knocks and print a total.
- Build a knock alarm with a buzzer.
