# Analog inputs
The Pi's GPIO pins only know HIGH and LOW. To measure a *voltage* (a knob, light, temperature) you add an **ADC** chip that turns it into a number.
**Voltage divider:** two resistors in series between 3.3 V and GND; the voltage at the junction is `Vout = 3.3 × R2 / (R1 + R2)`. Put a sensor whose resistance changes (LDR, thermistor) as one of the two and the junction voltage follows it. An 8-bit ADC returns 0–255: `volts = value / 255 × 3.3`.
