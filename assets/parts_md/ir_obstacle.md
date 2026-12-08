# IR obstacle sensor

**What it is.** A small board that sends out invisible infrared (IR) light and looks for the reflection. Think of a bat, but with light: if something is in front, light bounces back and the sensor notices. When it sees a reflection, the **OUT** pin goes **LOW**. When nothing is there, OUT stays **HIGH**. That "LOW means detected" style is called **active-low**.

**What it's for.** Robot cars that avoid walls, a hand-wave switch, a door-opening alarm, a coin or object counter on a conveyor, or a "something is here" doorbell.

## How it works
- An IR LED shines forward. A matching IR receiver sits next to it.
- A light-coloured object in front reflects the light back; the receiver sees it.
- A chip on the board (a comparator) turns that into a clean HIGH or LOW on OUT.
- Dark or black objects absorb the light and may be missed on real hardware. Sunlight also contains IR and can confuse it.

Example: the sensor reads HIGH (1) in an empty room. Your hand comes close, the reflection appears, and OUT drops to LOW (0).

## Pins and legs
- **VCC** (power in): connect to the Pi 3V3 pin.
- **GND** (ground): connect to a Pi GND pin.
- **OUT** (output): HIGH normally, LOW when an obstacle is detected. Connect to a GPIO pin.

## Wiring
- **Step 1:** `VCC -> 3V3`, `GND -> GND`.
- **Step 2:** `OUT -> GPIO17`.
- **Why 3V3?** From 5 V the OUT pin swings to 5 V, which is too much for a GPIO pin. Circuitville warns about it (see `concepts/3v3-vs-5v`).

```
3V3 -> VCC     GND -> GND     OUT -> GPIO17
```

## Example code
```python
from gpiozero import DigitalInputDevice   # a plain on/off input
s = DigitalInputDevice(17)                # OUT is wired to GPIO17
# value is 1 for HIGH and 0 for LOW; LOW means something is in front
print("clear" if s.value else "obstacle!")
```
Click the sensor in Circuitville to put your hand in front, then run again to see `obstacle!`.

## In Circuitville
The sensor is a toggle: click it to put your hand in front of it, and OUT goes LOW. Click again to remove it. Power it from 3V3 (Circuitville warns if OUT could reach a GPIO at 5 V).

## Common mistakes
- **Reading OUT backwards.** It is active-LOW: 0 means detected.
- **Powering from 5 V** into a GPIO (`concepts/3v3-vs-5v`).
- **OUT not wired**, so the GPIO floats (`concepts/floating-input`).
- **Missing common GND** between the sensor and the Pi.
- **Expecting a distance.** It only says "something" or "nothing" (for distance, use `components/hcsr04`).

## Safety and real-life notes
Real boards have a small trimmer screw to set the range (a few cm to about 30 cm). Sunlight, black surfaces and shiny surfaces change the range a lot.

## Try next
- Print a message only when the state changes.
- Light an LED when an obstacle is detected.
- Count how many times a hand passes (`concepts/digital-sensors`).
- Make a parking sensor that beeps faster when something is close (needs several sensors).
