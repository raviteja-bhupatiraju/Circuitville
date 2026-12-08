# Inductor (coil)

**What it is.** A coil of wire. Current flowing through a coil makes a magnetic field, and building up that field takes energy, so the coil **resists changes in current**. Think of a heavy flywheel or a loaded shopping trolley: it is slow to get moving, and once moving it does not want to stop. A coil is the same for current.

**What it's for.** Power supplies (the coil in a buck converter, `components/buck_converter`), filters, radio tuning, and as the basic idea inside motors, relays and solenoids. In a classroom it is the best way to see "current cannot jump".

**Inductance** is measured in **henries** (H). Real small coils are millihenries; Circuitville uses a big 10 H coil by default so the effect is slow enough to watch.

## How it works
- When you switch on, the current does not jump to V ÷ R (Ohm's law, `concepts/ohms-law`). It rises gradually with a **time constant τ = L ÷ R** (say "tau").
- Worked example: L = 10 H and R = 100 Ω. Then τ = 10 / 100 = 0.1 s. After about one τ the current has reached about 63 % of its final value, and after about five τ (0.5 s) it is essentially there. The final current is V / R, for example 5 V / 100 Ω = 50 mA.
- Once the current is steady, the coil is just a wire.
- When you switch the current off suddenly, the coil pushes back with a big voltage spike. This is why motors and relays need a **flyback diode** (`components/diode`, `concepts/inductors`).

It is the mirror image of a capacitor (`concepts/capacitors-and-rc`): a capacitor resists changes in *voltage*, a coil resists changes in *current*.

## Pins and legs
- **A** (passive): one end of the coil.
- **B** (passive): the other end.

There is no polarity: either way round works. Put it in series with a resistor, so the resistor sets R in τ = L ÷ R.

## Wiring
- **Step 1:** `3V3 -> switch or GPIO -> resistor -> inductor A`.
- **Step 2:** `inductor B -> GND`.
- **Step 3:** Measure the current with an ammeter (`components/ammeter`) in the loop and watch it climb slowly.
- **Why the resistor?** It limits the final current (`concepts/current-limiting`) and sets the time constant.

```
3V3 -> switch -> 100 ohm -> inductor A ... B -> GND
```

## In Circuitville
The part has one parameter, `henries` (default 10.0): the inductance. Circuitville uses a large value (10 H) so the effect is slow enough to watch; real coils are usually millihenries. The current builds up with τ = L ÷ R.

## Common mistakes
- **Expecting an instant jump.** The current rises slowly; that is the whole point.
- **No resistor in the loop.** Nothing limits the final current (a short circuit, `concepts/short-circuit`).
- **Forgetting the flyback diode** when you switch a coil or motor with a transistor.
- **Mixing up capacitors and coils.** A capacitor stores voltage; a coil resists current changes.

## Safety and real-life notes
A real coil can produce a spike of tens or hundreds of volts when switched off quickly. That spike can destroy transistors and GPIO pins. Always add a flyback diode across a coil load, cathode to the positive side. Real coils also have wire resistance and can get warm.

## Try next
- Change `henries` from 10 to 1 and see the current rise faster.
- Use a 1 kΩ resistor instead of 100 Ω: how does τ change?
- Compare with a capacitor in the same circuit.
- Switch the coil off and watch what the voltage does.

## Key words
- **Inductance:** how strongly a coil resists changes in current (henries).
- **Time constant τ:** L ÷ R, the time scale of the current rise.
- **Flyback diode:** a diode that absorbs the spike when a coil is switched off.
