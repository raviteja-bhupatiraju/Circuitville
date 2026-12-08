# Touch sensor (TTP223)

**What it is.** A capacitive touch pad: OUT goes HIGH while a finger touches it. *Capacitive* means it notices the tiny electrical effect your body has on the pad: your finger acts like a second plate of a capacitor (`concepts/capacitors-and-rc`). Think of a phone screen: no pressing needed, just a touch.

**What it's for.** A touch lamp that toggles on each tap, a doorbell, a hidden "button" behind plastic, a quiz-game buzzer.

## How it works
The chip measures the capacitance of the pad all the time. When a finger comes close, the capacitance rises. The chip notices the change and drives OUT high. When the finger leaves, OUT goes low again.

The chip drives OUT actively, both high and low, so the wire is never left floating and **no pull resistor is needed**. A normal push button just opens and closes, and needs a pull-up or pull-down (`concepts/floating-input`); this one doesn't.

Because OUT is HIGH when touched, the logic is the opposite of a normal button wired to GND.

## Pins and legs
- **VCC**: power. Connect to 3V3.
- **OUT**: HIGH while touched. Data flows from the sensor to the Pi. Connect to a GPIO pin.
- **GND**: ground.

## Wiring
- **Step 1:** VCC to 3V3, GND to GND.
- **Step 2:** OUT to GPIO17.

`3V3 -> VCC`, `OUT -> GPIO17`, `GND -> GND`

## Example code
```python
from gpiozero import Button

pad = Button(17, pull_up=False)       # reads HIGH when touched
pad.when_pressed = lambda: print("touched")    # runs when a finger arrives
```
Press and hold the sensor on the canvas: "touched" appears.

A touch lamp that toggles on each tap:

```python
from gpiozero import Button, LED
from signal import pause

pad = Button(17, pull_up=False)     # the module drives OUT HIGH when touched
led = LED(27)

pad.when_pressed = led.toggle       # each tap flips the lamp
pause()
```

## In Circuitville
Press and hold the sensor to touch it. OUT is HIGH while you hold it.

## Common mistakes
- **Using `Button(17)` with its default pull-up.** The logic is the wrong way round: the Pi fights the sensor. Use `pull_up=False`.
- **Nothing happens.** VCC or GND is missing.
- **Touches seem random on a real board.** Long wires or a breadboard near mains cables add noise. Keep wires short.
- **Powered from 5 V** while OUT goes to a GPIO. OUT would then be 5 V (`concepts/3v3-vs-5v`).
- **Expecting it to stay on.** Many boards output only while touched; the lamp code above toggles on each tap.

## Safety and real-life notes
Real TTP223 boards have jumper pads on the back to switch between momentary and toggle mode, and between active HIGH and active LOW. Check yours. It is not suitable as a safety switch.

## Try next
- Print "touched" and "released".
- Toggle an LED on each tap.
- Count taps and print the total.
- Make a two-pad quiz game with two sensors and two LEDs: whoever touches first wins.
