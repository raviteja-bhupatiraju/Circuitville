# Slide switch

**What it is.** A three-pin switch with a little slider. COM (the "common" pin) connects to pin 1 when slid one way and to pin 2 the other way. Think of a railway points lever: one track in, two possible tracks out, and the lever stays where you leave it.

**What it's for.** Mode selectors (easy/hard, manual/auto), a power-on/off switch for a project, a left/right choice that should stay put.

## How it works
Inside, a metal contact is attached to the slider. It always touches COM, and it also touches either pin 1 or pin 2, never both. This kind of switch is called **SPDT** (single pole, double throw): one common, two choices.

Because the slider stays where you put it (unlike a push button), the circuit keeps its state without you holding anything.

A GPIO pin can only read a clean high or low if it is *always* connected to something. Wire COM to the GPIO and pin 1 to GND. When COM reaches pin 1, the GPIO is pulled to GND and reads low. When the slider moves to pin 2 (unconnected), the GPIO is connected to nothing, and the Pi's built-in pull-up resistor lifts it to high. See `concepts/floating-input`.

## Pins and legs
- **COM**: the common pin, the one that always connects. Wire to a GPIO.
- **1**: connects to COM on one side. Wire to GND.
- **2**: connects to COM on the other side. Optional; you can leave it unwired when you only need on/off.

## Wiring
- **Step 1:** COM to a GPIO pin (for example GPIO2).
- **Step 2:** Pin 1 to GND.
- **Step 3:** Leave pin 2 unwired (the pull-up inside the Pi makes the pin read high on that side).

`GPIO2 -> COM ... pin 1 -> GND`

## Example code
```python
from gpiozero import Button

s = Button(2)       # gpiozero turns on the built-in pull-up resistor for us
# is_pressed is True when the GPIO is pulled to GND
print("slider is on the GND side" if s.is_pressed else "slider is on the other side")
```
Slide the switch and run it again; the message changes.

## In Circuitville
Click the switch to slide it.

## Common mistakes
- **Leaving pin 2 unwired and expecting a clean "off".** The pin is then just floating, so you still need the pull-up. `Button` provides it.
- **Turning the pull-up off.** The reading flickers randomly on the unwired side.
- **Wiring COM to GND and pin 1 to the GPIO.** Works the same, but then the GPIO floats on the other side.
- **Expecting it to spring back.** It does not. Use a push button for momentary contact.
- **Mixing up which pin is COM.** On a real switch it is usually the middle or the odd one out; check the datasheet.

## Safety and real-life notes
Small slide switches are rated for tiny currents (often 0.3 A or less). They are fine for GPIO signals but not for switching a motor or a mains lamp.

## Try next
- Light an LED when the slider is on the GND side.
- Use it as a mode switch: blink slowly on one side, fast on the other.
- Wire pin 2 to 3V3 as well, so COM is always driven either high or low (then you no longer rely on the pull-up).
- Compare with `components/toggle_switch` and `components/button`.
