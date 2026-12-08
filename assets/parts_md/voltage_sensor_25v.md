# Voltage sensor module (0-25 V)

**What it is.** A board with a 30 kΩ / 7.5 kΩ voltage divider. S is one fifth of the input voltage, so a 3.3 V ADC can measure up to 16.5 V (the board is rated for 25 V). Think of a "volume knob" that always turns the voltage down to one fifth, so a small chip can safely read a bigger voltage.

**What it's for.** Battery monitors (is my 9 V or 12 V battery getting flat?), solar-panel monitors, checking a power supply, a home-made voltmeter.

## How it works
A **voltage divider** (`concepts/voltage-dividers`) uses two resistors in series. Here 30 kΩ on top and 7.5 kΩ at the bottom. The output sits between them:

S = VIN x 7.5 / (30 + 7.5) = VIN x 0.2 = **VIN / 5**

Worked example: a 12 V battery gives S = 12 / 5 = 2.4 V, which an ADC (3.3 V reference) can read safely. A 16.5 V input gives exactly 3.3 V: the limit. Above that the ADC is overloaded, even though the board survives up to 25 V.

To get the real voltage back: **VIN = S x 5**.

The divider has a fairly high resistance (about 6 kΩ seen from S), so a low-impedance ADC input reads very slightly low.

## Pins and legs
- **VIN+**: the positive voltage to measure.
- **VIN-**: the negative side. On the board it is already joined to `-`.
- **−** (GND): ground. Connect it to the Pi GND, and to the measured source's negative.
- **S**: the scaled signal (VIN / 5). Connect to an ADC input.
- **+**: not connected on the real board either; leave it open.

## Wiring
- **Step 1:** Source + to VIN+, source − to VIN-.
- **Step 2:** `-` to the Pi GND (shared with the ADC).
- **Step 3:** S to the ADC's AIN0 (`components/pcf8591` or `components/ads7830`).

`battery + -> VIN+ ... battery − -> VIN- and Pi GND ... S -> ADC AIN0`

## Example code
```python
import smbus2

bus = smbus2.SMBus(1)                          # I2C bus 1
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
s = raw / 255 * 3.3                            # voltage on the S pin
print(round(s * 5, 2), "V measured")           # multiply by 5 to undo the divider
```
Connect a `components/battery` to VIN and the printed value follows its voltage.

## In Circuitville
No slider: connect a `battery` or other source to VIN. S = VIN / 5 with a 6 kΩ source impedance (so it reads slightly low into a low-impedance ADC). Circuitville warns above 25 V and when S passes 3.3 V.

## Common mistakes
- **Forgetting to multiply by 5.** You read one fifth of the real voltage.
- **Not sharing GND.** The ADC and the measured source need a common ground.
- **Measuring more than 16.5 V.** S goes above 3.3 V and the ADC saturates or is damaged.
- **Connecting `+`.** It does nothing; leave it open.
- **Reading AC mains.** This module is for DC only. Never connect it to mains.

## Safety and real-life notes
Keep to the module's 25 V rating, and never connect it to mains or anything unfamiliar. With an 8-bit ADC the resolution is about 0.06 V per step after scaling.

## Try next
- Print the battery voltage.
- Light a red LED when it drops below 10 V.
- Measure two batteries in series.
- Compare with the `components/voltmeter` reading.
