# Rotary encoder (KY-040)

**What it is.** A knob with no end stops: it spins round and round and clicks as it goes. Unlike a potentiometer (`components/potentiometer`) it doesn't report a position, it reports *movement*: each click tells you "one step this way". Inside, two contacts (A = CLK and B = DT) open and close in a pattern as you turn; which one changes first tells you the **direction**. It also has a push button (SW) built into the shaft.

**What it's for.** Volume and menu knobs, setting a temperature, scrolling through a list, controlling a motor speed up and down, or any dial that should never "run out".

## How it works
- As you turn, CLK and DT switch on and off in a repeating pattern, but slightly out of step with each other (called *quadrature*).
- Clockwise: CLK changes first, then DT. Anticlockwise: DT changes first, then CLK.
- The Pi watches both and counts steps up or down. See `concepts/rotary-encoder` for pictures of the pattern.
- Pressing the shaft closes the separate SW button.

Worked example: you turn right 5 clicks, then left 2. The count goes 0 → 5 → 3. The number is relative: the encoder never knows an absolute angle.

## Pins and legs
- **CLK (A):** one of the two signal outputs. Connect to a GPIO.
- **DT (B):** the second signal output. Connect to another GPIO.
- **SW (button):** the push button. Goes LOW when pressed. Connect to a GPIO.
- **+ (3V3):** power, connect to 3V3.
- **GND:** connect to GND.

If direction is reversed, swap the two pin numbers in your code.

## Wiring
- **Step 1:** + to 3V3 and GND to GND.
- **Step 2:** CLK to GPIO17 and DT to GPIO27.
- **Step 3:** SW to GPIO22 (optional).
- **Step 4:** No extra resistors: the module has its own pull-up resistors (`concepts/floating-input`).

```
+ -> 3V3   GND -> GND   CLK -> GPIO17   DT -> GPIO27   SW -> GPIO22
```

## Example code
```python
from gpiozero import RotaryEncoder
enc = RotaryEncoder(17, 27, max_steps=100)    # CLK on 17, DT on 27, steps limited to +/-100
enc.when_rotated = lambda: print(enc.steps)   # print the step count at every click
```
You should see the count change each time you press ↻ or ↺ in Circuitville. Right gives a positive count and left gives a negative one.

## In Circuitville
Select it and press **↻ Right**, **↺ Left** or **● Push** in the inspector. There are no parameters to set.

## Common mistakes
- **Nothing happens:** forgot power (+) or ground.
- **Direction reversed:** swap the CLK and DT pin numbers.
- **Counts jump or skip:** contact noise. gpiozero handles it; if you build your own decoder see `concepts/debouncing`.
- **Using the wrong rail:** keep + on 3V3 so the signals are safe for the Pi (`concepts/3v3-vs-5v`).
- **Expecting an absolute position:** an encoder only counts changes.

## Safety and real-life notes
- Spinning fast can make a cheap encoder miss steps.
- Each click is a "detent"; some encoders give 2 or 4 counts per click.

## Try next
- Dim an LED with the knob.
- Use the push button to reset the count.
- Make a volume bar on `components/led_bar`.
- Set a limit of 0..10 with `max_steps`.

## Key words
- **Quadrature:** two signals offset so you can tell direction.
- **Detent:** one click of the knob.
- **Pull-up:** resistor holding a line HIGH.
