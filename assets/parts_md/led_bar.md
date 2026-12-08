# LED bar graph

**What it is.** Ten LEDs in one flat block, like a row of ten tiny lamps on a shelf. Each LED has its own anode (A, the positive side) and its own cathode (K, the negative side), so each one is a separate LED in the same package.

**What it's for.**
- Level meters and progress bars.
- A volume display that follows a sensor.
- "Knight Rider" chasers and other light animations.
- Showing a number in binary.

## How it works
Each of the ten LEDs works exactly like a single `components/led`: current flows in at the anode, out at the cathode, and the LED lights. An LED has a fixed forward voltage and needs a series resistor to limit its current (see `concepts/current-limiting`).

Worked example, 220 Ω resistor from a 3.3 V pin with a red LED (about 2 V): (3.3 − 2) / 220 ≈ 6 mA. Ten LEDs on at once = 60 mA total, spread over ten pins, so each pin only supplies 6 mA.

Why not share one resistor? The resistor sets the current for the whole branch. If you share it between LEDs on ten different pins, the current splits differently depending on how many are lit, so the brightness changes as you add LEDs.

## Pins and legs
- **A1-A10**: anodes (+) of the ten LEDs. Each goes to a GPIO through its own resistor. Current flows in here.
- **K1-K10**: cathodes (−) of the ten LEDs. All of them go to GND. Current leaves here.

## Wiring
- **Step 1:** connect all cathodes **K1-K10** to GND (a short wire between them is fine).
- **Step 2:** for each LED, connect a GPIO to a 220 Ω resistor and the other end of the resistor to that LED's anode.
- **Step 3:** use ten GPIOs: 5, 6, 13, 19, 26, 12, 16, 20, 21 and 8 in the example.

```
GPIO5 -> 220 ohm -> A1 ... K1 -> GND   (repeat for A2..A10)
```

Ten LEDs = ten pins (or one shift register, see `concepts/shift-register`).

## Example code
```python
from gpiozero import LEDBoard
# one number per LED, in order A1..A10
bar = LEDBoard(5, 6, 13, 19, 26, 12, 16, 20, 21, 8)
bar.value = (1, 1, 1, 0, 0, 0, 0, 0, 0, 0)    # the first three LEDs on, the rest off
```
You should see three LEDs lit at one end of the bar.

## In Circuitville
Set the **color** parameter (red, yellow, green, blue or white). Each LED behaves like the single LED, with its own burn-out check, so each needs its own resistor. All ten LEDs share the colour you choose.

## Common mistakes
- **Sharing one resistor.** The brightness changes with how many LEDs are on.
- **No resistor on one LED.** That LED burns out (in Circuitville it stays dark until reset).
- **Mixing up A and K sides.** The LED stays dark. The anodes go to the GPIOs, the cathodes to GND.
- **Missing GND on K pins.** Nothing lights; connect every cathode (K1-K10).
- **Wrong pin order in code.** The lit LED is not the one you expect. List the pins in A1..A10 order.

## Safety and real-life notes
- Ten LEDs at full brightness is a lot of current if you drive them directly. Keep each at a few mA, or use a driver chip such as the `components/uln2003_array`.
- Real bars are often the same width but different colours; bright ones can be dazzling.
- The package orientation matters: look for a printed dot or a notch that marks pin 1.

## Try next
- Light the LEDs one at a time in a loop to make a chaser.
- Use `bar.value` with a number from a sensor to make a volume meter.
- Make a "bounce" that sweeps up and back down.
- Show a number from 0 to 10 as a bar of that many LEDs.
