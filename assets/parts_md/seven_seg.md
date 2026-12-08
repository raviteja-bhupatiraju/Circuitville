# 7-segment display

**What it is.** Eight little LEDs shaped like a figure 8: seven bars (a to g) plus a decimal point (dp). Light the right bars and you can draw any digit, like the display on a pocket calculator or a microwave. It is just eight separate LEDs sharing one common pin (COM).

**What it's for.** Counters, clocks, dice, scoreboards, timers, and showing a sensor reading as a number.

## How it works
- Each segment is a normal LED (`components/led`): it needs current through it, and a resistor to limit it (`concepts/current-limiting`).
- A **common cathode** display connects all the minus sides together. COM goes to GND and a HIGH on a segment pin lights it.
- A **common anode** display connects all the plus sides: COM goes to 3V3 and a LOW lights a segment (backwards).
- The segments are labelled around the shape: a is the top bar, b is top right, c bottom right, d bottom, e bottom left, f top left and g the middle bar.

Worked example (3.3 V, red segment drops about 2 V): with 220 Ω each segment takes (3.3 − 2) ÷ 220 ≈ **6 mA**. Showing "8" lights all seven segments, about 42 mA total from the pins.

Segments for each digit:
- **0:** a b c d e f
- **1:** b c
- **2:** a b d e g
- **3:** a b c d g
- **4:** b c f g
- **5:** a c d f g
- **6:** a c d e f g
- **7:** a b c
- **8:** a b c d e f g
- **9:** a b c d f g

## Pins and legs
- **A, B, C, D, E, F, G:** the seven bar segments. Each goes to its own GPIO through a resistor.
- **DP:** the decimal point. Same wiring as a segment; leave it unconnected if unused.
- **COM:** the shared pin. Connect to GND (common cathode) or 3V3 (common anode).

## Wiring
- **Step 1:** COM to GND (common cathode).
- **Step 2:** Each of A to G through its own 220 Ω resistor to a GPIO: for example a=17, b=18, c=27, d=22, e=23, f=24, g=25.
- **Step 3:** DP through a resistor to another pin if you want it.
- Resistors go on every segment, not on COM, so each bar has its own current limit.

```
GPIO17 -> 220 ohm -> A ... (same for B to G) ... COM -> GND
```

## Example code
```python
from gpiozero import LEDBoard
from time import sleep

display = LEDBoard(17, 18, 27, 22, 23, 24, 25)      # segments a b c d e f g
DIGITS = {            # which segments (a..g) are on for each digit
    0: "abcdef", 1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg",
    5: "acdfg", 6: "acdefg", 7: "abc", 8: "abcdefg", 9: "abcdfg",
}

def show(n):
    # for each of a..g: 1 if that segment is lit for this digit, else 0
    display.value = tuple(1 if s in DIGITS[n] else 0 for s in "abcdefg")

while True:
    for n in range(10):
        show(n)           # draw the digit
        print(n)          # also print it
        sleep(0.5)        # wait half a second
```
You should see the display count 0 to 9 forever.

## In Circuitville
- Parameter **common**: `cathode` by default (COM to GND, HIGH lights a segment). Set it to `anode` for a common-anode display (COM to 3V3, LOW lights).

## Common mistakes
- **No resistors:** segments or pins burn out.
- **Wrong COM rail:** a common-anode display needs LOW to light a segment.
- **Wrong letter wiring:** digits come out scrambled. Check each of a-g against its pin.
- **One shared resistor:** brightness changes with the digit shown.
- **Dim display:** resistors too big.

## Safety and real-life notes
- A Pi pin allows about 16 mA, and all pins together about 50 mA, so don't drive many segments at full current.
- For more than one digit, use a shift register (`components/shift_register_74hc595`) to save pins.

## Try next
- Count 0 to 9 and back down.
- Show a dice roll when a button is pressed.
- Add the decimal point.
- Show the value of a knob.

## Key words
- **Segment:** one LED bar of the display.
- **Common cathode / anode:** the shared pin goes to GND or to the supply.
