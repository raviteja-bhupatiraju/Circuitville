# Solenoid (12 V push-pull)

**What it is.** A coil of wire with a steel plunger. When 12 V flows (about 400 mA), the coil becomes an electromagnet and the plunger shoots out (a "push" solenoid); a spring pulls it back when off. Think of a doorbell's hammer or a door-lock bolt.

**What it's for.** Door locks, vending-machine mechanics, valves, a pen plotter's pen lifter, a "punch" in a pinball game.

## How it works
Current through a coil makes a magnetic field. That field pulls the iron plunger in or pushes it out. Turn off the current and the field vanishes, so the spring wins.

The coil is 30 Ω (the `ohms` parameter). By Ohm's law (`concepts/ohms-law`): I = V / R = 12 / 30 = **0.4 A**. That is 400 mA, far more than a GPIO pin can supply (a few mA), so a transistor must do the switching (`concepts/transistor-switch`).

A coil also stores energy in its magnetic field. When you switch it off suddenly, the field collapses and the coil kicks out a large voltage spike (see `concepts/inductors`). This **flyback** spike can destroy the transistor. A **flyback diode** across the coil gives it a safe path.

## Pins and legs
- **Terminal A**: one end of the coil. Connect to the +12 V supply.
- **Terminal B**: the other end. Connect to the transistor's collector or drain.

There is no polarity: the coil works either way round.

## Wiring
- **Step 1:** 12 V supply + to Terminal A.
- **Step 2:** Terminal B to a TIP120 collector (`components/npn_tip120`) or IRLZ44N drain (`components/nmos_irlz44n`).
- **Step 3:** Emitter/source to the supply GND **and a Pi GND**.
- **Step 4:** **Flyback diode across the coil**, stripe (cathode) to +12 V (`components/diode`, or `components/schottky_1n5819`).
- **Step 5:** GPIO to the transistor base through 1 kΩ.

`GPIO17 -> 1 kΩ -> base ; +12 V -> coil -> collector ; emitter -> GND ; diode across coil, stripe to +12 V`

## Example code
```python
from gpiozero import OutputDevice
from time import sleep

lock = OutputDevice(17)     # the GPIO that drives the transistor
lock.on()                   # plunger shoots out
sleep(0.5)                  # keep it short, the coil gets hot
lock.off()                  # spring pulls it back
```
You should see the plunger rectangle slide out and the label read "pushed out", then "released".

## In Circuitville
A 30 Ω coil. The plunger rectangle slides out when the voltage passes about 70 % of 12 V, and the label shows "pushed out" / "released". Switching it off without a diode raises `back_emf` (error), the kick that destroys the transistor. A 1N4007 or a Schottky counts as the diode. `load_overvoltage` over 15.6 V. Mechanical stroke is a simple threshold, not a force curve.

## Common mistakes
- **Driving it directly from a GPIO.** It cannot supply 400 mA; the pin could be damaged.
- **No flyback diode.** `back_emf` error; on real hardware, a dead transistor.
- **Diode backwards.** It then short-circuits the supply whenever the transistor is on (`concepts/short-circuit`). The stripe goes to +12 V.
- **No common ground** between the 12 V supply and the Pi: the transistor never switches.
- **Plunger doesn't move.** The voltage is too low (below about 8.4 V).

## Safety and real-life notes
Push solenoids are made for short bursts. Holding one on for a long time overheats the coil. Never run 12 V into a Pi pin: 3.3 V logic only. Keep fingers away from the plunger.

## Try next
- Pulse it once when a button is pressed.
- Make it "click" 5 times in a row with a short delay.
- Hold it out for only 0.2 s to see the minimum pulse that works.
- Add an LED to show when it is energised.
