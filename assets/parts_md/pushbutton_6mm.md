# Push button (6 mm tactile)

**What it is.** The small square tactile button in most breadboard kits. It connects its two pins only while you press it, like a doorbell. Electrically it is the same as the `components/button`: a switch that is open until pushed.

**What it's for.** Starting and stopping things, game controls, doorbells, menu navigation, and counting presses. It is the simplest way for a person to give the Pi a yes/no signal. See `concepts/digital-sensors`.

## How it works
- Inside, a metal dome sits above two contacts. Pressing it touches them together and connects Pin A to Pin B.
- Releasing it lets a spring open the contacts again.
- On a real 4-legged button, legs on the same side are already connected inside; legs across are connected only when pressed.
- A Pi input pin needs a defined level when the button is open. The Pi has built-in pull-up resistors that hold the pin HIGH by default (see `concepts/floating-input`). Pressing connects it to GND, so it reads LOW.

Worked example: with the internal pull-up (around 50 kΩ), the pin sits at 3.3 V when open and 0 V when pressed. The current through the button is only 3.3 ÷ 50 000 ≈ 0.07 mA, so it is very safe.

## Pins and legs
- **Pin A:** one side of the switch. Connect to a GPIO pin.
- **Pin B:** the other side. Connect to GND.

Polarity doesn't matter: either way round works.

## Wiring
- **Step 1:** Connect Pin A to GPIO2.
- **Step 2:** Connect Pin B to GND.
- **Step 3:** No resistor needed, since the Pi's internal pull-up holds the pin HIGH.

```
GPIO2 -> button -> GND
```

## Example code
```python
from gpiozero import Button
b = Button(2)           # button between GPIO2 and GND; internal pull-up is enabled
b.wait_for_press()      # pause until the button is pressed
print("pressed!")
```
You should see "pressed!" printed once you click and hold the button on the canvas. Use `b.is_pressed` in a loop to check continuously.

## In Circuitville
Click and hold it on the canvas; it is a momentary switch that closes while held. Behaviour matches the `components/button`.

## Common mistakes
- **Reads random values:** no pull-up or pull-down, so the pin floats (`concepts/floating-input`). `Button` fixes this for you.
- **Button shorts 3.3 V to GND:** a button between the 3.3 V rail and GND with no resistor is a `concepts/short-circuit`.
- **Reads inverted:** wired to GND means pressed = LOW. `gpiozero` hides this for you.
- **Counts several presses for one:** contacts bounce (`concepts/debouncing`).
- **Wrong legs on a 4-pin button:** use legs that are on opposite sides.

## Safety and real-life notes
- Tactile buttons are rated for low voltage and current; do not switch mains or motors with them.
- Real contacts "bounce" for a few milliseconds; `gpiozero` filters this for you.

## Try next
- Light an LED (`components/led`) while the button is held.
- Toggle the LED with each press using `led.toggle`.
- Count presses and print the count.
- Add a second button and make a two-player reaction game.

## Key words
- **Momentary:** only on while held.
- **Pull-up:** a resistor holding the pin HIGH.
- **Bounce:** rapid on/off flicker when contacts meet.
