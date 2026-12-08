# Ammeter

**What it is.** A meter that measures the **current** flowing through it, in milliamps (mA) here. 1000 mA = 1 A. Current is the flow of electric charge, like the amount of water passing a point in a pipe each second. An ammeter is a flow meter that you build into the pipe.

**What it's for.** Checking how much current an LED, a motor or a whole circuit uses; proving that Ohm's law works (`concepts/ohms-law`); finding out whether a GPIO pin is being asked for too much.

## How it works
- Current is a flow *through* the circuit, so the meter has to be part of the loop. **Cut** the circuit at one point and put the meter in the gap, so all the current passes through it. This is called connecting **in series**.
- A real ammeter has a very small resistance, so it barely changes the current it is measuring.
- **Worked example:** a 9 V battery drives a 1 kΩ resistor. Ohm's law: I = V ÷ R = 9 V ÷ 1000 Ω = 0.009 A = **9 mA**. Put the ammeter in the loop and it should show about 9 mA. Replace the resistor with 470 Ω and you will see about 19 mA.

## Pins and legs
- **+ (current in)**: current enters here. Connect it towards the battery's + side.
- **− (current out)**: current leaves here. Connect it onward to the rest of the circuit, back towards −.
- Polarity matters: if you swap them, the reading goes negative.

## Wiring
- **Step 1:** Build your circuit and make sure it works without the meter.
- **Step 2:** Pick one wire in the loop and remove it, creating a gap.
- **Step 3:** Connect the two cut ends to the ammeter: the end coming from **+** goes to **+ (current in)**, the other end to **− (current out)**.
- Schematic: `battery + -> ammeter + ... ammeter − -> resistor -> LED -> battery −`.
- See `concepts/using-meters` for a guide to all the meters.

## In Circuitville
- Place it in the loop like any part and read the number it shows.
- It acts like a near-zero-resistance wire, so it does not change your circuit.
- Because of that, putting it **across** a battery (instead of in series) creates a short circuit and Circuitville reports it.

## Common mistakes
- **Connecting it across a component (in parallel).** Its tiny resistance makes a short circuit. Fix: always insert it in series, in a gap.
- **Connecting it straight across a battery.** Huge current, hot battery, error message. Fix: put the load in the loop too.
- **Reading 0 mA.** The loop is open somewhere, or the meter is in a branch with no current. Fix: check the circuit is complete.
- **Negative reading.** The meter is backwards. Fix: swap + and −.
- **Forgetting units.** The display is in mA, not A.

## Safety and real-life notes
- A real multimeter has fuses inside its current ranges. If you put it across a supply, the fuse can blow (or worse). Always insert it in series.
- Start on the highest current range when you do not know the value.
- Real meters add a small voltage drop (the "burden voltage"), which can slightly change very small currents.

## Try next
- Measure the current through an LED with a 330 Ω resistor (`components/led`, `components/resistor`).
- Change the battery `volts` to 3, 5, 9 and watch the current.
- Swap the resistor for a bigger one and check I = V ÷ R.
- Put two LEDs in parallel and compare the total current with one LED (`concepts/series-and-parallel`).
