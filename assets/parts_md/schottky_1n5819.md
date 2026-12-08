# Schottky diode (1N5819)

**What it is.** A diode is a one-way valve for electricity: current flows from the **anode** to the **cathode** but not back. A Schottky diode is a fast one with a low voltage drop of about 0.3 V (a 1N4007 drops 0.7 V), rated 1 A. The striped end is the cathode.

**What it's for.** The best **flyback diode** for motors and relays (see below), and a good reverse-polarity protector so a battery plugged in backwards cannot hurt your circuit. Also used in small power supplies.

## How it works
- Forward direction (anode more positive than cathode): the diode conducts after about 0.3 V.
- Reverse direction: it blocks.
- A motor or relay coil is an *inductor* (`concepts/inductors`). When you switch it off, it tries to keep the current flowing and makes a high-voltage spike. A diode placed across the coil, backwards, gives that current a safe path and the spike is tamed. This is the **flyback** job.
- Because it drops less voltage than a normal diode, it wastes less power and reacts faster.

Worked example: a motor taking 0.5 A through a 0.3 V drop wastes 0.3 × 0.5 = 0.15 W. A 1N4007 at 0.7 V would waste 0.35 W.

## Pins and legs
- **+ anode:** the plain end. Current flows in here. Connect it to the transistor side of the load.
- **− cathode:** the end with the stripe. Current flows out. Connect it to the + side of the supply.

## Wiring
- **Step 1:** Put the motor between the supply (+) and your transistor's collector or drain.
- **Step 2:** Connect the diode across the motor, **reversed**: cathode (stripe) to the supply + side.
- **Step 3:** Connect the anode to the transistor side of the motor.
- Normally the diode sees reverse voltage and does nothing. Only at switch-off does it conduct.

```
supply(+) -> motor -> transistor collector
diode: cathode (stripe) -> supply(+) ; anode -> collector
```

## Example code
```python
# no code needed: it simply sits across the motor
# (anode -> transistor collector, cathode -> motor +)
```
Run your motor code as usual. With the diode in place, no `diode` or flyback warning should appear when it switches off.

## In Circuitville
- Behaves as a diode with Vf of about 0.3 V that rises a little with current.
- `diode_overcurrent` above 1 A.
- The loads in this library (vibration motor, solenoid, pump, fan) recognise it as a flyback diode.
- The older plain `dc_motor` only recognises the 1N4007 `diode` part (`components/diode`).

## Common mistakes
- **Diode the wrong way round:** it conducts straight through and short-circuits the supply (`concepts/short-circuit`). The stripe must go to +.
- **Diode missing:** spikes can damage the transistor.
- **Used with a `dc_motor`:** that part only recognises the 1N4007.
- **Over 1 A:** `diode_overcurrent`.
- **Mixed up the stripe:** remember, stripe = cathode = the side current leaves.

## Safety and real-life notes
- Real Schottky diodes leak a bit in reverse, especially when hot.
- The 1N5819 handles 1 A continuously, but in motor stalls current may spike higher.
- Voltage rating is 40 V; keep supplies below that.

## Try next
- Add it across a motor and check that the warning disappears.
- Compare against the 1N4007 (`components/diode`).
- Put it in series with a battery for reverse protection.
- Measure the drop with a voltmeter (`concepts/using-meters`).

## Key words
- **Anode / Cathode:** the + and − ends of a diode.
- **Flyback:** a spike from a coil when current is cut.
- **Vf:** forward voltage drop.
