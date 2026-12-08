# Tilt switch

**What it is.** A tiny metal ball in a can. Tilt it and the ball rolls against two contacts and connects them. Think of a marble rolling into a doorway to close a circuit.

**What it's for.** A "don't move me" alarm, a device that wakes up when picked up, a simple level or orientation sensor, a fall alarm, a toy that reacts when you shake it.

## How it works
The two pins are not connected while the ball sits at the other end. Tilt the part and the ball rolls into the contacts, closing the circuit like a push button. Tilt it back and it opens again. So it is just a switch that is operated by gravity instead of a finger. It cannot tell you *how much* it is tilted, only "tilted" or "not tilted".

A GPIO pin needs a defined level when the switch is open. Using gpiozero's `Button`, the Pi's built-in pull-up resistor holds the pin high. Closing the switch then pulls the pin to GND (low). See `concepts/floating-input`.

## Pins and legs
- **Pin A**: one contact. Connect to a GPIO pin.
- **Pin B**: the other contact. Connect to GND.

There is no polarity: either leg can go either way.

## Wiring
- **Step 1:** Pin A to a GPIO pin (for example GPIO2).
- **Step 2:** Pin B to GND.
- **Step 3:** No resistor needed; `Button` uses the Pi's internal pull-up.

`GPIO2 -> tilt switch -> GND`

## Example code
```python
from gpiozero import Button, LED, Buzzer
from signal import pause

tilt = Button(2)         # the tilt switch is wired like a push button
led = LED(17)            # warning light
buzzer = Buzzer(27)      # warning sound

def alarm():
    print("Tilted!")
    led.blink(0.1, 0.1)       # flash fast
    buzzer.beep(0.1, 0.1)     # beep fast

def calm():
    led.off()
    buzzer.off()

tilt.when_pressed = alarm     # the ball closes the switch
tilt.when_released = calm     # the ball rolls away
pause()
```
Click the switch to tilt it: the LED flashes and the buzzer beeps. Click again to stop.

## In Circuitville
Click it to tilt it.

## Common mistakes
- **Contact bounce.** When it is shaken, the ball rattles and gives many quick on/off readings. Wait a moment before trusting it, or use `bounce_time` (`concepts/debouncing`).
- **Wired the wrong way up.** A tilt switch is only closed in one orientation. Mount it so the "off" position is the normal one.
- **No ground wire.** Without pin B to GND the pin never goes low.
- **Turning the pull-up off.** The pin then floats.
- **Expecting an angle.** It only reports on/off.

## Safety and real-life notes
Some tilt switches contain a drop of mercury; the ball type used here does not. Do not switch more than a few milliamps through it.

## Try next
- Print "Tilted!" when you click it.
- Make a "don't move me" alarm that stays on until you press a reset button.
- Add `bounce_time=0.05` and compare how the readings change.
- Count how many times the switch was tilted.
