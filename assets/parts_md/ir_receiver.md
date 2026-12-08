# IR receiver (VS1838)

**What it is.** A small three-legged module that turns the infrared (IR) flashes from a TV-style remote into a clean electrical signal. Think of an ear tuned to one particular whistle: it ignores everything else. Inside is a light sensor, an amplifier and a filter tuned to a remote's flicker rate (about 38 kHz). OUT idles **HIGH** and drops **LOW** while a signal arrives.

**What it's for.** Controlling a lamp, robot or fan with an old TV remote, or building a remote-controlled toy.

## How it works
- A remote key makes the remote's IR LED flicker very fast in a pattern of short bursts.
- The module detects those bursts and filters out ordinary light.
- While a burst arrives, OUT goes LOW. Between bursts it is HIGH.
- Real remotes use a specific code (like NEC): the length of the pulses tells which key was pressed. Your program times the pulses to decode them.

Example: you press a key. OUT is HIGH, then drops LOW for about 9 ms (the start burst), then flickers in a pattern.

## Pins and legs
- **VCC** (power in): connect to the Pi 3V3 pin.
- **GND** (ground): connect to a Pi GND pin.
- **OUT** (output): idles HIGH, goes LOW during a signal. Connect to a GPIO.

## Wiring
- **Step 1:** `VCC -> 3V3`, `GND -> GND`.
- **Step 2:** `OUT -> GPIO17`.
- Power from 3V3 so OUT never exceeds 3.3 V (`concepts/3v3-vs-5v`).

```
3V3 -> VCC     GND -> GND     OUT -> GPIO17
```

## Example code
```python
from gpiozero import DigitalInputDevice          # a plain on/off input
ir = DigitalInputDevice(17)                      # OUT is on GPIO17
# the pin falls LOW while a signal arrives, so it "deactivates"
ir.when_deactivated = lambda: print("remote key!")
```
Press and hold the receiver in Circuitville and you should see `remote key!`.

## In Circuitville
Press and hold the receiver, or hold a key on an **IR remote** part on the same canvas. Circuitville shows OUT going LOW for as long as a key is held; it doesn't produce the real NEC pulse train. The remote shows the key's code on its own label.

## Common mistakes
- **Expecting HIGH when a signal arrives.** This module is *active LOW*.
- **Pointing the remote away.** The receiver needs a line of sight.
- **No GND** shared with the Pi.
- **Powering from 5 V** into a GPIO (`concepts/3v3-vs-5v`).
- **Trying to read it too slowly** on real hardware. Decoding needs microsecond timing.
- **Floating OUT** if it is unwired (`concepts/floating-input`).

## Safety and real-life notes
Bright sunlight and some lamps can flood the sensor. On a real Pi, use a library (such as LIRC) to decode the pulses; this is hard to do reliably in plain Python.

## Try next
- Print a message when a key is pressed and when it is released.
- Toggle an LED each time a key arrives.
- Count how many presses happen in 10 seconds.
- Use different keys on the IR remote part to choose different LEDs.
