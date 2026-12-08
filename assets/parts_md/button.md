# Push button

**What it is.** A switch that connects its two pins only while pressed. Think of a doorbell: push and the circuit is joined, let go and it is broken again. This type is "momentary" (it springs back).

**What it's for.** Telling your program "a human did something": turning an LED on, counting presses, starting a timer, a reaction game, a doorbell.

## How it works
- Not pressed: the two pins are not connected, like a gap in a wire. No current flows.
- Pressed: metal inside joins the two pins, like a closed gate. Current can flow.
- A Pi input pin needs to see a clear HIGH or LOW. If a pin is connected to nothing it **floats** and reads random values (`concepts/floating-input`). The fix is a **pull-up resistor** that gently holds the pin HIGH until the button pulls it LOW. The Pi has one built in, and gpiozero's `Button` turns it on for you.
- **Worked example:** `GPIO pin - button - GND`. Not pressed: the pull-up holds the pin at 3.3 V, reads HIGH. Pressed: the pin is joined to GND (0 V), reads LOW. gpiozero hides this and reports "pressed".

## Pins and legs
- **Pin A**: one side of the switch. Connect to a GPIO pin.
- **Pin B**: the other side. Connect to GND.
- The button has no polarity: the two pins are interchangeable.

## Wiring
- **Step 1:** `GPIO2 -> Pin A`.
- **Step 2:** `Pin B -> GND`.
- Schematic: `GPIO2 -> button -> GND` (the easy way, using the Pi's built-in pull-up).
- No resistor is needed with this wiring, because the Pi's internal pull-up does the job.

## Example code
```python
from gpiozero import Button
b = Button(2)             # button wired between GPIO2 and GND
b.wait_for_press()        # the program waits here until you press the button
print("pressed!")         # then this runs
```
Press and hold the button on the canvas and "pressed!" appears.

For LED control, `when_pressed` and `when_released` run a function for you:
```python
from gpiozero import LED, Button
from signal import pause

led = LED(17)
button = Button(2)          # wired between GPIO2 and GND

button.when_pressed = led.on      # button down -> LED on
button.when_released = led.off    # button up -> LED off

pause()                     # keep the program running, waiting for events
```

## In Circuitville
- Click and hold the button on the canvas to press it; let go to release.
- There are no parameters.
- Real buttons "bounce" (flicker for a few ms); see `concepts/debouncing`.

## Common mistakes
- **Wiring the button to 3V3 and not setting `pull_up=False`/`pull_down`.** The pin then "floats" (`concepts/floating-input`). Fix: use `GPIO - button - GND` with the default `Button(pin)`.
- **Connecting the button between 3V3 and GND directly.** That is a short circuit (`concepts/short-circuit`). Fix: always have a GPIO pin on one side.
- **Counting one press as many.** Fix: use `when_pressed` or `wait_for_press` rather than looping on the pin.
- **Using the wrong GPIO number in code.** Nothing happens. Fix: match the `Button(...)` number to the wire.
- **Wiring the two pins on the same side of a 4-leg button.** Always "on". Fix: put the wires on opposite corners.

## Safety and real-life notes
- Real tactile buttons often have 4 legs: two pairs joined inside. Use diagonal legs to be safe.
- Real buttons bounce for a few milliseconds.
- Never connect a button to a voltage above 3.3 V on a GPIO.

## Try next
- Make an LED light while you hold the button (`components/led`).
- Count presses and print the total.
- Add a second button for "off" (`components/pushbutton_6mm`).
- Make the LED toggle on each press instead of while held.
