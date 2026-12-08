# Darlington transistor (TIP120)

**What it is.** Two transistors wired into one package so the first boosts the second. Imagine a small tap that opens a medium tap that opens a huge one. The result is a gain around 1000 and a rating up to **5 A**. It is the classic cheap driver for motors, solenoids, pumps and relays.

**What it's for.** Anything that needs far more current than a GPIO can give: a 12 V pump, a solenoid lock, a fan, a motor you want to speed-control with PWM (`concepts/pwm`). The Pi pin only has to supply a couple of milliamps.

## How it works
- A Darlington has *two* base-emitter junctions in a row, so it needs about **1.4 V** on the base to turn on (2 × 0.7 V).
- Gain (β) is about 1000: collector current ≈ β × base current.
- When fully on it still drops about **1 V** from collector to emitter (Vce(sat)). That wasted voltage becomes heat.

Worked example: GPIO at 3.3 V and a 1 kΩ base resistor gives (3.3 − 1.4) ÷ 1000 = **1.9 mA** of base current, close to 2 mA. With β = 1000 that supports up to about 1.9 A of load. A 12 V pump taking 500 mA is fine. Power wasted as heat is about 1 V × 0.5 A = 0.5 W.

## Pins and legs
- **Base (b):** control input. GPIO through 1 kΩ.
- **Collector (c):** connect to the bottom of the load. The big current flows in here.
- **Emitter (e):** connect to GND.

Front view, left to right: **Base, Collector, Emitter**.

## Wiring
- **Step 1:** Emitter to GND.
- **Step 2:** Load between the supply (+) and the collector.
- **Step 3:** Put a flyback diode across the load (stripe toward +). Motors and solenoids kick back voltage when switched off. See `components/diode`, `components/schottky_1n5819` and `concepts/inductors`.
- **Step 4:** GPIO17 to the base through 1 kΩ.
- **Step 5:** Join the supply GND to a Pi GND.

```
GPIO17 -> 1 kohm -> Base
+12V -> motor (diode across it) -> Collector ... Emitter -> GND
```

## Example code
```python
from gpiozero import PWMOutputDevice
motor = PWMOutputDevice(17)   # GPIO17 drives the base through 1 kohm
motor.value = 0.5             # half power: the pin pulses on and off quickly
```
You should see the motor running at about half speed. Set `motor.value = 0` to stop and `1` for full speed.

## In Circuitville
- Needs about 1.4 V on the base (two junctions) and always drops about 1 V from collector to emitter (Vce(sat)), so a 5 V load only sees about 4 V.
- Parameter **beta** defaults to 1000.
- The internal diode is ignored: add your own flyback diode.
- Events: `bjt_not_saturated`, `bjt_overcurrent` (5 A).
- A 12 V solenoid on a TIP120 works; a 3.3 V load will not get full voltage.

## Common mistakes
- **3.3 V load barely runs:** the 1 V drop leaves too little. Use a higher supply, or a logic-level MOSFET (see `concepts/transistors-basics`).
- **No flyback diode:** spikes can destroy the transistor.
- **Missing common ground:** the load never switches.
- **Base wired directly to GPIO:** add the 1 kΩ resistor.
- **Pins misread:** check Base, Collector, Emitter order on your package.

## Safety and real-life notes
- At more than about 1 A, add a heatsink: the 1 V drop makes real heat.
- Check the supply voltage matches the load.
- Never drive mains loads directly.

## Try next
- Make a motor speed up by changing `motor.value` in steps of 0.25.
- Remove the flyback diode in Circuitville and see what changes.
- Replace the motor with a pump or solenoid.
- Compare with an N-channel MOSFET.

## Key words
- **Darlington:** two transistors in one, giving huge gain.
- **Vce(sat):** the voltage lost across a fully-on transistor.
- **Flyback diode:** catches voltage spikes from coils.
