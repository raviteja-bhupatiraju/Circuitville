# Reed switch + magnet

**What it is.** Two thin metal blades sealed in a glass tube. When a magnet comes close, the blades are pulled together and touch, closing the circuit. Take the magnet away and they spring apart. Imagine two fingers that reach for each other whenever a magnet is nearby. Because it is just a switch, it works without any power of its own.

**What it's for.** Door and window sensors (magnet on the door, switch on the frame), a lid-open alarm, speed counters on bicycle wheels, and "is the drawer shut?" detectors.

## How it works
- The two blades are made of magnetic metal.
- A magnet's field magnetises them so they attract each other and touch.
- Touching closes the circuit between Pin A and Pin B. Moving the magnet away opens it again.
- Like any switch, it has no polarity and needs a pull-up so the Pi sees a clear HIGH when open (`concepts/floating-input`).

Worked example: GPIO2 is held at 3.3 V by the internal pull-up. When the magnet comes near, the switch connects the pin to GND and it reads 0 V (LOW). The current is tiny: 3.3 ÷ 50 000 ≈ 0.07 mA.

## Pins and legs
- **Pin A:** one side of the switch. Connect to a GPIO pin.
- **Pin B:** the other side. Connect to GND.

Either way round works.

## Wiring
- **Step 1:** Pin A to GPIO2.
- **Step 2:** Pin B to GND.
- **Step 3:** No resistor needed: the Pi's internal pull-up holds the pin HIGH when open.

```
GPIO2 -> reed switch -> GND
```

## Example code
```python
from gpiozero import Button
door = Button(2)                          # reed switch between GPIO2 and GND
door.wait_for_press()                     # "pressed" means magnet near = door closed
print("Door is closed")
door.wait_for_release()                   # magnet moved away
print("Door is open!")
```
You should see the messages appear as you toggle the magnet in Circuitville.

## In Circuitville
Click it to bring the magnet close (it is a toggle named *magnet*): the contacts close while the magnet is near.

## Common mistakes
- **Reads random values:** no pull-up, so the pin floats. `Button` enables one for you.
- **Logic seems backwards:** the switch is *closed* when the magnet is *near*.
- **Magnet too weak or too far:** the blades need to be within a centimetre or two.
- **Wired from 3.3 V to GND with no resistor:** this is a `concepts/short-circuit`.
- **Glass cracked:** reed switches are fragile; don't bend the leads close to the glass.

## Safety and real-life notes
- Reed switches are only for low-voltage, small currents. Large currents weld the blades together.
- Strong magnets can hold the blades closed in the wrong position.

## Try next
- Light an LED (`components/led`) when the magnet is near.
- Build a door alarm that beeps when the door opens.
- Count how many times the magnet passes.
- Compare with `components/hall_sensor_ky024`.

## Key words
- **Reed:** a thin springy metal blade.
- **Normally open:** open until something closes it.
- **Pull-up:** resistor holding a pin HIGH.
