# Why an LED needs a resistor (current limiting)

Think of electricity like water. **Voltage** is the pressure, **current** is how much flows. An LED is like a wide-open pipe: once it turns on, almost nothing stops the flow, so it takes as much as the supply will give — and burns out.

A **resistor** in series is a narrow section that caps the flow. **Ohm's law:** `current = voltage ÷ resistance`.

Example: red LED (drops ≈2 V) on a 3.3 V pin with 330 Ω: `(3.3 − 2.0) ÷ 330 ≈ 4 mA`. Bright enough, very safe.

## Limits to remember
- One GPIO pin: stay under **16 mA**.
- All GPIO pins together: about **50 mA**.
- A typical LED: **20 mA** maximum.

If a pin has to supply more (motors, buzzers, relays) use a transistor — a later guided project.
