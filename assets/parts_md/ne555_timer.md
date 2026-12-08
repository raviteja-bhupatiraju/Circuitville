# 555 timer (NE555 / TLC555)

**What it is.** The most famous timer chip. Think of it as a tiny metronome you build with a resistor and a capacitor: it ticks on its own, with no code. Two **comparators** (circuits that ask "is this voltage higher than that one?") watch THRESH and TRIG against 2/3 and 1/3 of the supply, and set or reset a **flip-flop** (a one-bit memory) that drives OUT and a discharge transistor on DISCH. Add a resistor and a capacitor and it blinks an LED (**astable**), makes a timed pulse when triggered (**monostable**), or acts as a latch. Its output can also clock a CD4017 for a LED chaser.

**What it's for.**
- A blinking LED with no microcontroller (astable).
- A timed pulse: "keep the light on for 5 seconds after one press" (monostable).
- A clock for counters such as the `components/ic_cd4017` chaser.
- Learning how RC timing (`concepts/capacitors-and-rc`) works.

## How it works
A capacitor charges through a resistor, like a bucket filling through a narrow pipe. The 555 watches the bucket level:
- When the voltage reaches **2/3 of the supply**, THRESH says "full" and the chip flips OUT low and opens the discharge switch (DISCH to GND), so the bucket empties.
- When it falls to **1/3 of the supply**, TRIG says "empty" and the chip flips OUT high and closes the switch, so it starts filling again.

Repeat forever and you get a square wave on OUT.

Worked example (astable) with R1 = 1 k, R2 = 10 k and C = 47 µF:
- Frequency ≈ 1.44 / ((R1 + 2 R2) × C) = 1.44 / (21 000 × 0.000047) ≈ **1.46 Hz** (a blink about every 0.7 s).
- High time = 0.693 × (R1 + R2) × C = 0.693 × 11 000 × 0.000047 ≈ **0.36 s**.

Monostable example: R = 100 k and C = 10 µF gives a pulse of 1.1 × R × C = 1.1 × 100 000 × 0.00001 = **1.1 s**.

## Pins and legs
- **GND (1)**: ground. Connect to GND.
- **TRIG (2)**: trigger input. Below 1/3 of supply, OUT goes high. In astable it is joined to THRESH. In monostable it is held high by a 10 k pull-up and pulled low briefly to start.
- **OUT (3)**: the output. Connect to an LED (with resistor) or a GPIO.
- **RESET (4)**: low = chip off. Connect to VCC for normal running.
- **CTRL (5)**: control voltage. Leave open, or add 10 nF to GND for less noise.
- **THRESH (6)**: threshold input. When above 2/3 of supply, OUT goes low.
- **DISCH (7)**: discharge. A switch to GND while OUT is low; it empties the capacitor.
- **VCC (8)**: power. NE555 needs 4.5 V or more; TLC555 works from 2 V.

## Wiring
Astable (a blinker):
- **Step 1:** VCC (8) and RESET (4) to the supply, GND (1) to ground.
- **Step 2:** R1 from VCC to DISCH (7).
- **Step 3:** R2 from DISCH (7) to THRESH (6), and TRIG (2) joined to THRESH (6).
- **Step 4:** C from THRESH (6) to GND.
- **Step 5:** OUT (3) to an LED with a 330 Ω resistor to GND, or to a GPIO.

Monostable:
- R from VCC to THRESH and DISCH (joined), C from there to GND, TRIG held high by a 10 k pull-up and pulled low briefly to start the pulse of 1.1 R C.

```
VCC -> R1 -> DISCH -> R2 -> THRESH=TRIG -> C -> GND     OUT -> 330 ohm -> LED -> GND
```

## Example code
```python
from gpiozero import DigitalInputDevice
out = DigitalInputDevice(17)        # 555 OUT (the NE555 swings to about VCC - 1.7 V = 3.3 V at 5 V)
out.when_activated = lambda: print("tick")     # run this each time OUT goes high
```
In the astable example above you should see "tick" about 1.5 times per second.

## In Circuitville
Thresholds are the CTRL pin voltage (2/3 VCC through the internal 5 k divider unless you drive CTRL) and half of it; TRIG wins over THRESH, RESET low wins over both. DISCH is a switch to GND while OUT is low. Set the **variant** parameter: NE555 (bipolar: needs 4.5 V or more, OUT high is VCC - 1.7 V, about 0.1 V low) or TLC555 (CMOS: works from 2 V, rail-to-rail output). Power an NE555 from 5 V and a TLC555 from 3.3 V if the output goes to a Pi pin. An unconnected TRIG or THRESH is ignored; an unconnected RESET is reported.

Timing accuracy: the capacitor is stepped by the engine's clock. At 1x speed the measured astable frequency is within about 2 % of the formula and the monostable pulse within about 5 %. The error grows with the simulation speed (about 5 % at 5x, 12 % at 10x, the period gets shorter) because a bigger time step has to be taken per update. Keep the speed at 1x when you measure frequencies.

## Common mistakes
- **No output at all.** RESET (4) is left open or low. Connect it to VCC.
- **NE555 does not work on 3.3 V.** It needs 4.5 V or more. Use 5 V, or choose the TLC555 variant.
- **5 V NE555 output into a Pi pin.** OUT high is VCC - 1.7 V, about 3.3 V at 5 V supply, which is just fine. A TLC555 powered from 5 V would give 5 V: do not feed that to a Pi pin.
- **Frequency is off.** Check the formula: R2 counts twice. Also keep simulation speed at 1x.
- **Wrong capacitor polarity** (electrolytic): the + leg goes toward THRESH, the − leg to GND.

## Safety and real-life notes
- Real resistors and capacitors vary by 5-20 %, so real blink rates differ from the formula.
- The NE555 can supply about 200 mA, enough to drive an LED or a small relay directly, but not a motor.
- Electrolytic capacitors leak, so long timings (minutes) are unreliable.

## Try next
- Build the astable example and watch the LED blink about 1.5 times a second.
- Double C to 100 µF and see the blink slow down.
- Swap NE555 for TLC555 and power it from 3.3 V.
- Build the monostable and make a button start a 1-second pulse.
