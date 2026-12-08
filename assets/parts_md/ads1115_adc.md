# ADS1115 16-bit ADC (4 channels)

**What it is.** The Pi cannot read analog voltages (smoothly varying ones like a knob position or a light level); its pins only see HIGH or LOW. An **ADC** (analog-to-digital converter) is a translator: it measures a voltage and gives your program a number. Imagine a ruler that measures voltage instead of length. The ADS1115 is a very precise one: **16-bit** means it splits its range into 65,536 steps. It has four inputs, a **programmable gain amplifier** (PGA, a built-in "zoom" for small voltages) and a **differential** mode (measure the difference between two inputs). (The 12-bit ADS1015 works the same way.)

**What it's for.** Reading potentiometers, light sensors (LDR dividers), thermistors and joysticks; battery-voltage monitors; precise sensors that give tiny voltages. See `concepts/analog-inputs`.

## How it works
- Your analog signal goes into one of **A0-A3**.
- The chip compares it to an internal reference and converts it to a signed 16-bit number.
- You choose the **full scale** (PGA): ±6.144, ±4.096, ±2.048, ±1.024, ±0.512 or ±0.256 V. A smaller range means finer steps.
- It talks to the Pi over I2C (`concepts/i2c`) on two wires, SDA and SCL.

**Worked example.** At ±4.096 V full scale, one step is 4.096 ÷ 32768 = 0.125 mV. A potentiometer giving 1.65 V reads about 13,200. At ±6.144 V the step is 0.1875 mV. Remember: an input may never exceed VCC, even if the range is bigger.

## Pins and legs
- **SDA**: I2C data, both directions. To GPIO2.
- **SCL**: I2C clock, from the Pi. To GPIO3.
- **VCC**: power, 3V3 from the Pi.
- **GND**: ground. To a Pi GND (and the ground of your sensors).
- **A0, A1, A2, A3**: analog inputs. Never above VCC, never below GND.
- **ALERT/RDY**: optional output. Can signal "conversion ready" or a threshold alarm (comparator). Leave unconnected if unused.

The **ADDR** pin picks the address: GND = `0x48` (default), VDD = `0x49`, SDA = `0x4A`, SCL = `0x4B`; set the **address** parameter to match.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `GPIO2 -> SDA`, `GPIO3 -> SCL`. The Pi already has pull-up resistors on these lines.
- **Step 3:** Connect your sensor's output to `A0`. Share its GND with the ADC GND.
- Schematic: `3V3 -> pot -> GND, pot wiper -> A0`.

## Example code
```python
import board, busio, adafruit_ads1x15.ads1115 as ADS   # libraries for I2C and this chip
from adafruit_ads1x15.analog_in import AnalogIn
i2c = busio.I2C(board.SCL, board.SDA)   # open the I2C bus
ads = ADS.ADS1115(i2c)                  # talk to the chip at the default address 0x48
chan = AnalogIn(ads, ADS.P0)            # use input A0
print(chan.value, chan.voltage)         # raw number and volts
```
Turn your sensor and the voltage should change.

## In Circuitville
- The inputs `A0..A3` read the real voltage of whatever you connect to them (relative to the chip's GND).
- Registers: conversion `0x00` (16-bit signed, MSB first), config `0x01` (OS, MUX, PGA, MODE, data rate, comparator bits; power-on value `0x8583`), low / high thresholds `0x02` / `0x03`.
- The OS bit always reads 1, so single-shot conversions are finished at once; write OS = 1 to start one, or select continuous mode and the result follows the inputs.
- Full scale follows the PGA: 6.144, 4.096, 2.048, 1.024, 0.512, 0.256 V. All eight MUX settings (4 single-ended, 4 differential) are supported.
- The ALERT pin works as a comparator (traditional or window, active low or high, latching) and is released when disabled; the conversion-ready pulse mode and the data-rate / conversion-time settings are not simulated.

## Common mistakes
- **Setting the PGA to ±6.144 V and expecting 6 V of range.** Inputs may not exceed VCC (3.3 V here).
- **Mixing up the differential MUX codes.** You read the wrong pair. Check the datasheet table.
- **Wrong address.** Nothing answers. Match the ADDR wiring and the **address** parameter.
- **Missing common GND** with the sensor: noisy or wrong values.
- **Forgetting the pull-ups on the I2C lines** (the Pi has them; a setup without a Pi may not).

## Safety and real-life notes
- Never exceed VCC + 0.3 V on any input; it can damage the chip.
- Inputs are high-impedance: unconnected inputs float (`concepts/floating-input`) and read random values.

## Try next
- Connect a potentiometer to A0 and print the voltage as you turn it (`components/potentiometer`).
- Change the PGA gain and see how resolution changes.
- Read a second sensor on A1.
- Try a differential reading between A0 and A1.

## Key words
- **ADC**: converts a voltage to a number.
- **Resolution**: number of steps (16-bit = 65,536).
- **PGA**: programmable gain amplifier, sets the input range.
- **Differential**: measures the difference between two inputs.
