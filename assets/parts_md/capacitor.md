# Capacitor

**What it is.** Two metal plates very close together with an insulator between. Current can't flow *through* it, but charge piles up on the plates: a tiny rechargeable battery that fills and empties very quickly. Another picture: a small water tank. Water (charge) flows in and the level (voltage) rises; open the tap and it drains.

**What it's for.** Smoothing out power (a "reservoir" next to a chip), timing circuits (with a resistor), filtering noise, and keeping a short pulse of power for a motor start.

## How it works
- **Capacitance** is measured in farads. Real parts are **microfarads (µF)**. A 100 µF capacitor holds 100 µC of charge per volt.
- Uncharged, it acts like a wire: a big surge of current flows at first.
- Charging through a resistor R, its voltage rises in an exponential curve with **time constant τ = R × C**. After 1 τ it has reached 63 % of the supply, after 5 τ it is effectively full.
- Fully charged, no current flows: it acts like a broken wire. It keeps its voltage until something discharges it.
- **Worked example:** R = 10 kΩ and C = 100 µF. τ = 10,000 Ω × 0.0001 F = **1 second**. After 1 s it is at 63 % of the supply (about 3 V of a 5 V supply), after 5 s it is full. Use R = 1 kΩ and the same capacitor charges ten times faster (τ = 0.1 s). See `concepts/capacitors-and-rc`.

## Pins and legs
- **+ (long leg)**: the positive leg. Connect to the more positive side of the circuit.
- **− (short leg)**: the negative leg, usually marked with a stripe on the can. Connect to the more negative side (GND).
- Electrolytic capacitors have polarity: never connect them backwards.

## Wiring
- **Step 1:** Put a resistor in series with the supply: `battery + -> resistor -> capacitor +`.
- **Step 2:** Connect `capacitor − -> battery −`.
- **Step 3:** Watch the voltage across the capacitor with a voltmeter (`components/voltmeter`).
- Schematic: `5 V -> 10 kΩ -> capacitor(+) ... capacitor(−) -> GND`.
- Use the resistor to limit the surge when the capacitor is empty (`concepts/current-limiting`).

## Example code
```python
# no Python: a capacitor is just a part in the circuit.
# Watch its charging curve with a voltmeter across it.
```

## In Circuitville
- Parameters: `uf` (capacitance in µF, default 100) and `max_v` (voltage rating, default 16 V).
- Select the capacitor and press **Discharge** in the inspector to empty it.
- Use the **Speed** control to watch slow charging faster.
- Above `max_v` an electrolytic can bulge or burst.

## Common mistakes
- **Connecting an electrolytic backwards.** It can overheat or burst. Fix: long leg to +, short leg (striped) to −.
- **Exceeding `max_v`.** Bulging or bursting. Fix: choose a rating comfortably above the supply (for example 16 V for a 5 V circuit).
- **Charging with no resistor.** A huge surge flows at the start. Fix: always add a resistor.
- **Expecting DC to pass through.** Once charged, no current flows. Fix: use it for timing, smoothing or AC.
- **Touching a charged capacitor and trusting it is empty.** It keeps its voltage. Fix: discharge it first.

## Safety and real-life notes
- A big charged capacitor can give a nasty spark or shock; always discharge through a resistor, not a wire.
- Electrolytic capacitors can burst if reversed or over-volted.
- Real capacitors have tolerances of ±20 % and leak a little.

## Try next
- Charge it through 10 kΩ and read the voltage after 1 s.
- Use 1 kΩ and compare the charging time.
- Press **Discharge** and restart.
- Make an LED fade out slowly by running it from the capacitor (`components/led`).

## Key words
- **Capacitance**: how much charge the part stores per volt (farads, F).
- **τ (time constant)**: R × C, the time to reach 63 % charge.
- **Electrolytic**: a polarised capacitor with + and − legs.
