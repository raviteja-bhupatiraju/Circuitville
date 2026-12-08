# The transistor as a switch
A GPIO pin can give about 16 mA. A motor or relay coil wants 100 mA or more. A **transistor** is the go-between: a *small* current into its **base** lets a *big* current flow from **collector** to **emitter** (about 100× bigger for a 2N2222).

```
 +5V ──── load ──── Collector
 GPIO ── 1 kΩ ──── Base        Emitter ──── GND
```
- The **base resistor** limits the pin's current. (3.3 V − 0.7 V) ÷ 1 kΩ ≈ 2.6 mA → the transistor can pass ≈ 260 mA.
- Always connect **grounds together** (Pi GND and load supply GND).
- **Inductive loads (motors, relays, solenoids)** make a voltage spike when switched off: put a **flyback diode** across the load, stripe towards +.
