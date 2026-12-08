# Toggle switch

**What it is.** A switch you flip once and it *stays* put: on (connected) or off. A push button only connects while held. Think of a wall light switch.

**What it's for.** Power switches, an "armed / disarmed" switch for an alarm, mode selectors, a master "enable" for a project.

## How it works
Inside, a lever moves a metal blade that either touches a contact or doesn't. When the blade touches, the two pins are connected like a plain wire. When it is away, the pins are separated, with nothing between them. A latch mechanism holds the lever in whichever position you left it, so the state is remembered without any power.

To let a GPIO pin read that state you need it to be **either connected to GND or pulled up**, never floating (`concepts/floating-input`). The Pi has a built-in pull-up resistor. With gpiozero's `Button`, the pin reads high when the switch is open and low when it is closed (connecting the pin to GND).

## Pins and legs
- **Pin A**: one contact. Connect to a GPIO pin.
- **Pin B**: the other contact. Connect to GND.

There is no polarity: either leg can go either way.

## Wiring
- **Step 1:** Pin A to a GPIO pin (for example GPIO2).
- **Step 2:** Pin B to GND.
- **Step 3:** No resistor needed; `Button` turns on the internal pull-up.

`GPIO2 -> toggle switch -> GND`

## Example code
```python
from gpiozero import Button

sw = Button(2)       # same as a push button; the pull-up is built in
if sw.is_pressed:    # True when the switch is ON (closed to GND)
    print("armed")
else:
    print("disarmed")
```
Click the switch in Circuitville to flip it and run the program again; the message changes.

A version that reacts the moment you flip the switch:

```python
from gpiozero import Button, LED
from signal import pause

sw = Button(2)
led = LED(17)

sw.when_pressed = led.on      # switch flipped ON: light up
sw.when_released = led.off    # switch flipped OFF: light off
pause()                       # keep the program running
```

## In Circuitville
Click it to flip it.

## Common mistakes
- **Expecting it to release itself.** It doesn't; a button does.
- **No GND connection.** The pin never goes low.
- **Disabling the pull-up.** The pin floats and the reading jumps about.
- **Logic seems backwards.** "Pressed" means connected to GND, which is the ON position. It is not a fault.
- **Wiring it directly across 3V3 and GND.** That would short the supply (`concepts/short-circuit`).

## Safety and real-life notes
The metal contacts may bounce for a few milliseconds when flipped; use `bounce_time` (`concepts/debouncing`). For switching mains power, use a switch with the right rating, and ask a qualified adult.

## Try next
- Light an LED when the switch is ON.
- Print a message only when the switch changes (use `when_pressed`).
- Use it as an "armed / disarmed" switch for the tilt alarm in `components/tilt_switch`.
- Compare with `components/slide_switch` (3 pins) and `components/button` (momentary).
