# Resistor

**What it is.** A small part that *resists* the flow of electricity. Think of it as a narrow section of a water pipe: the narrower it is, the less water gets through. Resistance is measured in **ohms** (Ω). A *kΩ* (kilo-ohm) is 1000 Ω.

**What it's for.** The most common job on a Pi is **protecting an LED**. An LED will happily draw far more current than it can survive; a resistor in series keeps it to a safe amount (`concepts/current-limiting`). Resistors also set the "default" level of an input (pull-up / pull-down), divide voltages (`concepts/voltage-dividers`) and limit current into transistor bases.

## How it works
- Electrical current is like water flow; voltage is like water pressure; resistance is like the pipe width.
- Ohm's law ties them together: `current = voltage ÷ resistance` (`concepts/ohms-law`).
- A higher resistance means less current for the same voltage.
- Energy that doesn't go into the current becomes a little heat.

### How to pick a value
For a red LED on a 3.3 V pin the LED itself "uses up" about 2 V, leaving 1.3 V for the resistor. With 330 Ω that gives 1.3 ÷ 330 ≈ **4 mA**, clearly lit, and very safe. A Pi pin can give about 16 mA.

More examples at 3.3 V (1.3 V across the resistor):
- 100 Ω gives about 13 mA: bright, near the pin's limit.
- 1 kΩ gives about 1.3 mA: dim.
- 10 kΩ gives about 0.13 mA: barely visible.

## Pins and legs
- **A:** one end of the resistor.
- **B:** the other end.

There is no polarity, so either way round works. Put it in series with what you want to protect (current has to pass through both).

## Wiring
- **Step 1:** From the GPIO pin go to End A.
- **Step 2:** From End B go to the LED's anode (long leg).
- **Step 3:** LED cathode (short leg) to GND.

```
GPIO17 -> 330 ohm -> LED anode ... cathode -> GND
```

Real resistors show their value with coloured bands. For example orange-orange-brown is 330 Ω.

## Example code
```python
from gpiozero import LED
led = LED(17)    # LED on GPIO17 with a 330 ohm resistor in series
led.on()         # about 4 mA flows, the LED glows
```
You should see the LED light. Change the resistor value in Circuitville and watch the brightness and wire current change.

## In Circuitville
- Parameter **ohms** (default 330): resistance in ohms. 330 Ω is a good starting value for an LED on 3.3 V.
- Change **ohms** to 100, 1000, 10000 and watch the LED brightness and the current shown on the wire.

## Common mistakes
- **No resistor with an LED:** too much current (see `concepts/current-limiting`).
- **330 kΩ instead of 330 Ω:** the LED stays dark.
- **Resistor in parallel instead of series:** it then does nothing to limit the LED.
- **Using a too-small resistor:** the pin or LED can be overloaded.
- **Misreading colour bands:** double-check with a meter (`concepts/using-meters`).

## Safety and real-life notes
- Real resistors have a power rating (often 0.25 W). Power = voltage × current; stay well below it or they get hot.
- Real values have a tolerance (usually 5 %).

## Try next
- Set **ohms** to 100 and compare the brightness.
- Try 10 kΩ and see how dim the LED gets.
- Calculate the right resistor for a 5 mA LED with Ohm's law.
- Build a voltage divider from two resistors.

## Key words
- **Ohm (Ω):** unit of resistance.
- **Series:** in a line, so the same current flows through each part.
- **Current:** the flow of electricity, in amps (A) or milliamps (mA).
