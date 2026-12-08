# Capacitors and the RC time constant

A capacitor stores charge, and charge takes time to move through a resistor. That delay is the basis of timers, filters and flashers.

## Charging
Through a resistor R, a capacitor C charges toward the supply voltage V along an exponential curve:

`V_c(t) = V × (1 − e^(−t ÷ RC))`

The **time constant** is **τ = R × C** (ohms × farads = seconds).

| time | charged to |
|---|---|
| 1 τ | 63 % |
| 2 τ | 86 % |
| 3 τ | 95 % |
| 5 τ | 99 % |

Example: 10 kΩ × 100 µF = 1 s. After 3 s it is at 95 % of the supply.

## Discharging
Through a resistor, the voltage falls the same way: `V_c(t) = V₀ × e^(−t ÷ RC)`. After 1 τ it has dropped to 37 %.

## Remember
- **Bigger R or bigger C → slower.**
- At the instant you connect an empty capacitor it looks like a wire (a big surge of current). When it is full it looks like a break (no current).
- A capacitor can hold its charge for a long time after the supply is removed.
