# Voltmeter

**What it is.** A meter that measures the **voltage** (the electrical "pressure") between its two probes. Think of a pressure gauge on a water pipe: it tells you how hard the electricity is being pushed, not how much is flowing.

**What it's for.** Checking that a battery really gives 3 V, finding out how much voltage an LED or resistor "uses up", debugging a circuit that doesn't work, and proving Ohm's law to yourself. See `concepts/using-meters`.

## How it works
A voltage is always measured *between two points*. It is the difference in electrical pressure from one point to another. One point alone has no voltage.

## Connect it ACROSS the part
Touch the red probe to one side of the part and the black probe to the other side: the meter is **in parallel** with the part. It doesn't break the circuit. (An ammeter, `components/ammeter`, is the opposite: it goes *in series*, in the path of the current.)

A real voltmeter has a very high resistance (about 10 MΩ) so that it barely disturbs the circuit. Circuitville's does too: only a tiny current leaks through it. That is why you can connect it across anything without changing the circuit.

A reading is **positive** when the red probe (+) is at the higher voltage. Swap the probes and the sign flips.

Worked example: a 3.3 V supply, a 330 Ω resistor and an LED in series. Put the probes on both sides of the resistor: you might see about 1.5 V; across the LED about 1.8 V. The two add up to the 3.3 V supply (`concepts/series-and-parallel`).

## Pins and legs
- **+ (red probe)**: put it on the more positive point.
- **− (black probe)**: put it on the more negative point (often GND).

## Wiring
- **Step 1:** Decide which part you want to measure.
- **Step 2:** Red probe to the side that is closer to the battery +.
- **Step 3:** Black probe to the other side (or to GND).
- **Step 4:** Read the number. Never put it in the middle of the wire (that is how an ammeter works).

`red probe -> point A ... black probe -> point B ; voltmeter reads V(A) - V(B)`

## Example code
The voltmeter is used on the canvas, not from Python. Build the circuit, run it, then read the display. To read a voltage in code, use an ADC and a part like `components/voltage_sensor_25v`.

## In Circuitville
It shows the voltage between its probes. It has a very high resistance (about 10 MΩ) and has no parameters to change. Place it across the part you want to measure.

## Common mistakes
- **Connecting it in series** (in the middle of the wire). Nothing flows and it reads the whole supply or zero. Voltmeters go across.
- **Negative reading.** The probes are swapped. Nothing is wrong; just reverse them.
- **Reads 0 V.** One probe is not connected to anything, or both probes touch the same point.
- **Measuring across a part that is not powered.** Check the battery and switches.
- **Not on the part you meant.** Put the probes on the part's own legs.

## Safety and real-life notes
On real meters, pick the right range and the right socket for volts. Never measure mains voltage unless you are trained, with the proper meter.

## Try next
- Measure a battery directly.
- Measure the voltage across a resistor and across an LED in the same circuit.
- Verify that the voltages across series parts add up to the supply.
- Check Ohm's law: measure V across a resistor, then compare with I x R (`concepts/ohms-law`).
