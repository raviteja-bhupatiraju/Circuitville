# Inductors and the L/R time constant

An inductor opposes **changes in current**. Switch a coil of inductance L in series with a resistor R across a battery V and the current doesn't jump to V ÷ R: it climbs along a curve:

`I(t) = (V ÷ R) × (1 − e^(−t ÷ τ))`   with   **τ = L ÷ R**

Bigger L or smaller R → slower rise. It is the same curve as a capacitor charging, but for *current*.

When the current is steady the coil behaves like plain wire. When you try to cut the current suddenly the coil makes a voltage spike to keep it flowing: put a **diode** across coils that are switched on and off (relays, motors).
