# Analog joystick

**What it is.** A thumbstick like on a game controller. Inside are **two potentiometers** (knobs whose resistance changes as you turn them): one for left-right (**HORZ**) and one for up-down (**VERT**). Pressing the stick down clicks a push button (**SEL**). Think of two volume knobs at right angles, moved at once by one stick.

**What it's for.** Controlling a robot or servo, moving a cursor on a display, games, a pan/tilt camera.

## How it works
- Each potentiometer is a voltage divider (`concepts/voltage-dividers`) between VCC and GND. The middle ("wiper") connection gives a voltage anywhere from 0 V to VCC.
- Stick centred: both outputs sit near half of VCC. **Worked example:** on 3.3 V, centre = about 1.65 V; full right might be 3.3 V and full left 0 V.
- The Pi cannot read these voltages directly, so an ADC turns them into numbers (see `components/pcf8591` or `components/ads7830`). With an 8-bit ADC, centre is about 127 and the range is 0-255.
- **SEL** is a button with a pull-up: HIGH normally, LOW (0 V) while pressed.

## Pins and legs
- **VCC**: power, from 3V3.
- **VERT**: up-down voltage output. To an ADC channel.
- **HORZ**: left-right voltage output. To an ADC channel.
- **SEL (button)**: the push button output. To a GPIO (it pulls LOW when pressed).
- **GND**: ground.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `HORZ -> ADC channel 0`, `VERT -> ADC channel 1`.
- **Step 3:** `SEL -> GPIO17`.
- Schematic: `3V3 -> VCC ... HORZ -> ADC CH0, VERT -> ADC CH1, SEL -> GPIO17, GND -> GND`.
- Use 3V3, not 5V, so the outputs stay inside the 3.3 V ADC range (`concepts/3v3-vs-5v`).

## Example code
```python
from gpiozero import Button
sel = Button(17, pull_up=None, active_state=False)   # SEL has its own pull-up and goes LOW when pressed
sel.wait_for_press()                                 # wait until the stick is clicked
print("stick clicked!")
```
Click the stick (press and hold the part in Circuitville) and the message appears. For the two axes, read an ADC (see `concepts/analog-inputs`).

## In Circuitville
- Move the **Horizontal** and **Vertical** sliders (0-100 %, centre 50 %) in the inspector.
- Press and hold the part on the canvas to click the stick.

## Common mistakes
- **Powering it from 5 V while reading with a 3.3 V ADC.** The readings can exceed the converter's range. Fix: power from 3V3.
- **Connecting HORZ or VERT straight to a GPIO.** The pin only sees HIGH or LOW, not the position. Fix: use an ADC.
- **Expecting centre to read exactly zero.** Centre is half scale (and real sticks drift a bit). Fix: subtract the centre value and ignore a small "dead zone".
- **Axes swapped.** HORZ is left-right, VERT is up-down. Fix: swap the channel numbers.
- **SEL not responding.** Using a normal pull-up/pull-down setting that fights the module's pull-up. Fix: use the `pull_up=None, active_state=False` form above.

## Safety and real-life notes
- Cheap sticks wobble and never return to exactly the same centre value.
- The module is rated for low voltages; keep signals within the ADC and Pi limits.

## Try next
- Set both sliders to 50 and note the centre values.
- Click the stick and light an LED (`components/led`).
- Move the stick left and right to dim an LED (`concepts/pwm`).
- Add a "dead zone" so small movements around the centre are ignored.
