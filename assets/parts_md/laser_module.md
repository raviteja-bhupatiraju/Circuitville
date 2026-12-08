# Laser module (KY-008)

**What it is.** A tiny red laser pointer on a small board. Inside is a 650 nm **laser diode** (a diode is a part that lets current flow one way; a laser diode turns that current into a narrow, bright beam of red light). The board already carries a resistor so the diode does not burn out. Think of it as a very focused torch: all the light goes in one thin line instead of spreading out. **Never point it at eyes**, yours or anyone else's.

**What it's for.**
- A **tripwire** or light barrier: the beam hits a light sensor, and when something blocks it you know someone walked past.
- A pointer or a "cat toy" that you switch on and off from code.
- A beam-break counter, paired with an LDR (`components/ldr`) or a photodiode.

## How it works
The module has three pins but only two matter. The signal pin **S** goes through a 100 Ω resistor to the laser diode, and the diode's other side goes to GND. When S is HIGH, current flows through the resistor and the diode and the beam shines. When S is LOW, no current flows and it is dark.

The resistor sets how much current flows (see `concepts/ohms-law` and `concepts/current-limiting`). At 5 V the module draws about 30 mA, so it is bright. At 3.3 V (a Pi GPIO pin) it draws about 10 mA, so the beam is dimmer but still plenty for a tripwire. A GPIO pin can safely give about 16 mA, so 10 mA is fine; 30 mA is too much for a GPIO, which is why the always-on 5 V option below skips the GPIO.

## Pins and legs
- **S (signal)**: the control input. Connect it to a GPIO pin. HIGH = beam on, LOW = beam off. Current flows *out of* the GPIO and *into* this pin.
- **+ (middle, unused)**: the middle pin. On the real KY-008 board it is not connected to anything. Leave it unwired.
- **− (GND)**: the ground side. Always connect it to a Pi GND pin.

## Wiring
- **Step 1:** connect **−** to any Pi GND pin.
- **Step 2:** connect **S** to GPIO17.
- **Step 3 (optional):** if you want the beam always on, connect S to the Pi 5 V pin instead of a GPIO. It then draws about 30 mA from the 5 V rail, which is fine for that pin but not for a GPIO.

```
GPIO17 -> S ... − -> GND
```

No extra resistor is needed, because the board already has a 100 Ω one built in.

## Example code
```python
from gpiozero import LED      # a laser is just an on/off output, so LED works fine
from time import sleep
laser = LED(17)               # S is wired to GPIO17
laser.on(); sleep(1)          # GPIO17 goes HIGH: the beam shines for one second
laser.off()                   # GPIO17 goes LOW: the beam goes dark
```
You should see a red beam drawn on the canvas for one second, then it disappears.

## In Circuitville
S drives the laser through a 100 Ω resistor: about 30 mA at 5 V, about 10 mA at 3.3 V (dimmer beam). The canvas draws a red beam when it is on. `laser_gpio_overload` appears if more than 16 mA is pulled out of a GPIO pin. The middle pin is optional and ignored. Pair it with an LDR or a photodiode to build a beam-break sensor. This part has no parameters to change.

## Common mistakes
- **Nothing lights up.** The GND pin (−) is not connected, or S is wired to a different GPIO than your code uses. Check both wires.
- **Beam is dim.** You are driving it from 3.3 V. That is normal; it is only about a third of the power of 5 V.
- **`laser_gpio_overload` warning.** Something pulls more than 16 mA from a GPIO pin. Do not hang several lasers on one pin.
- **Expecting the middle pin to power it.** On the real board the middle pin does nothing. Power comes in through S.
- **Laser is always on.** S is wired to 5 V instead of a GPIO.

## Safety and real-life notes
- Even a small laser can hurt eyes. Never aim it at people, pets, windows or vehicles, and keep it away from shiny surfaces that bounce the beam.
- Aiming is fiddly on real hardware: the sensor is small and the beam must hit it exactly. Mount both parts firmly.
- To run several lasers or a stronger one, switch them from 5 V with a transistor (`components/npn_2n2222`) instead of a GPIO.

## Try next
- Make the laser blink once a second in a loop.
- Add an LED on another GPIO and make it copy the laser.
- Build a tripwire: put an LDR in the beam, read it through a `components/pcf8591`, and print "ALARM" when the reading drops.
- Add a buzzer (`components/buzzer_active`) that sounds when the beam is broken.

## Key words
- **Laser diode**: a diode that makes a narrow, single-colour beam of light.
- **Beam break**: blocking a light beam to signal that something passed.
- **nm (nanometre)**: the unit for the wavelength (colour) of light; 650 nm is red.
