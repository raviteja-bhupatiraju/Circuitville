# Voltage dividers

Two resistors in series across a supply **share** the voltage in proportion to their sizes. The voltage at the junction between them is

`V_out = V_in × R2 ÷ (R1 + R2)`

where R1 is the resistor between the supply + and the junction, and R2 is the one between the junction and 0 V.

Example: 9 V, R1 = 1 kΩ, R2 = 2 kΩ → V_out = 9 × 2 ÷ 3 = **6 V**.

## Why it matters
- Replace one resistor with a **potentiometer** and you have a smooth voltage control (a volume knob).
- Replace one with a **sensor whose resistance changes** (a light sensor, a thermistor) and the junction voltage follows the light or temperature. This is how almost every analog sensor is read.
- The divider only works well if whatever you connect to the junction draws **much less current** than flows through the resistors. A voltmeter (10 MΩ) is fine; an LED is not.
