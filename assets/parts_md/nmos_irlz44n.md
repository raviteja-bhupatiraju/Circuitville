# Logic-level N-MOSFET (IRLZ44N)

**What it is.** A voltage-controlled switch. "Logic-level" means it is designed to be fully on with a normal logic voltage: 3.3 V on the **gate** is enough to turn it fully on (about 0.03 Ω), and it can switch 47 A. The gate takes no DC current. Think of a heavy-duty light switch that a 3.3 V pin can flip with almost no effort. The usual choice for big motors, LED strips and lamps from a Pi.

**What it's for.**
- Dimming 12 V LED strips with PWM.
- Switching motors, pumps and lamps that are too big for a GPIO.
- Speed control of fans and DC motors.

## How it works
When the gate is above its threshold, a channel opens between drain and source. The on-resistance **Rds(on)** is the resistance left in that channel; for this part it is about 0.03 Ω when fully on. Low resistance means little voltage lost and little heat.

Worked example, a 12 V LED strip drawing 2 A:
- Voltage lost in the MOSFET = 2 A × 0.03 Ω = **0.06 V**.
- Heat = 2² × 0.03 = **0.12 W**. Barely warm, no heatsink needed.

A bipolar transistor would need a lot of base current to do the same. The MOSFET gate draws nearly nothing, so the GPIO pin is happy. See `concepts/transistors-basics`.

For dimming, switch the gate on and off quickly with PWM (`concepts/pwm`): the strip sees the average, so 30 % duty = 30 % brightness.

## Pins and legs
- **Gate (g)**: control input. Connect to a GPIO. High = on, low = off. Takes no DC current.
- **Drain (d)**: connect to the load's negative side. Current flows in here.
- **Source (s)**: connect to GND. Current flows out here.

Pins from the front: Gate, Drain, Source.

## Wiring
- **Step 1:** Source to GND (and join this GND to a Pi GND pin).
- **Step 2:** load between the supply and Drain (for example a 12 V strip + to 12 V, strip − to Drain).
- **Step 3:** Gate to GPIO17.
- **Step 4:** add 10 kΩ from Gate to GND so it stays off while the Pi boots.
- **Step 5:** with a motor or a coil, a flyback diode (`components/diode`) across the load: stripe toward the supply.

```
12V -> load -> Drain ... Source -> GND     GPIO17 -> Gate (10 kohm Gate -> GND)
```

## Example code
```python
from gpiozero import PWMOutputDevice
strip = PWMOutputDevice(17, frequency=1000)   # GPIO17 drives the gate; 1000 on/off cycles per second
strip.value = 0.3        # dim to 30 %
```
You should see the load run at about 30 % power.

## In Circuitville
Rds(on) follows the gate voltage (interpolated from the datasheet curve): off below 1.5 V, partly on at 2.5 V, fully on at 3.3-5 V. The body diode conducts the other way. Events: `mosfet_gate_drive_low` (gate below about 4.5 V while a load runs), `mosfet_hot`, `mosfet_overcurrent`, `mosfet_gate_floating` (gate wired to an input pin with no pull). Gate capacitance and switching losses are not modelled.

## Common mistakes
- **Load never turns on.** Source is not on GND, or the load is wired to the source side.
- **`mosfet_gate_floating`.** The gate is wired to an input pin with no pull. Add a 10 kΩ pull-down.
- **`mosfet_gate_drive_low`.** The gate is below about 4.5 V while a big load runs; check the voltage.
- **No common ground** between the Pi and the load's supply.
- **No flyback diode** on a motor: voltage spikes can damage the MOSFET.

## Safety and real-life notes
- On a real part the gate can be damaged above about ±16 V.
- Above a few amps use a heatsink and thicker wires.
- 3.3 V is "enough" but only just. At 5 V the part is even better.
- Gate capacitance matters at high switching speeds; a 100 Ω gate resistor is a good habit.

## Try next
- Drive a lamp with `strip.value = 1.0`, then 0.5, then 0.1.
- Remove the gate pull-down and see what the event log says.
- Switch a motor and add the flyback diode.
- Compare it with the `components/nmos_irf520` from the same 3.3 V pin.
