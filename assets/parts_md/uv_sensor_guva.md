# UV sensor (GUVA-S12SD)

**What it is.** A UV photodiode with an amplifier. The output voltage is about 0.1 V for each UV index. *UV* (ultraviolet) is the invisible light in sunlight that causes sunburn; the *UV index* is the number weather forecasts use for how strong it is. Think of a sunburn warning meter.

**What it's for.** A "do I need sunscreen?" meter, a weather station, a garden sun monitor, a project that shows UV level on a display or an LED bar.

## How it works
The sensor is a photodiode that only reacts to UV light. UV photons make a tiny current flow; an amplifier on the board turns it into a voltage you can measure (`concepts/analog-inputs`).

The output scales simply: **OUT = 0.1 V x UV index**. So index 3 gives 0.3 V, and index 11 gives 1.1 V. In the dark it is 0 V.

The Pi has no analog inputs, so read OUT with an ADC.

Worked example: the ADC reads 38 out of 255 with a 3.3 V reference. Volts = 38 / 255 x 3.3 = 0.49 V. UV index = 0.49 / 0.1 = about 4.9, i.e. "moderate to high".

## Pins and legs
- **VCC**: power. 3V3 works (2.5-5 V supply).
- **OUT**: the analog output. Data flows from the sensor to the ADC. Connect to an ADC input such as `components/pcf8591` AIN0 (or `components/ads7830`).
- **GND**: ground.

## Wiring
- **Step 1:** VCC to 3V3, GND to GND.
- **Step 2:** OUT to the ADC's AIN0.
- **Step 3:** The ADC on the I2C pins (`concepts/i2c`).

`3V3 -> VCC ... OUT -> ADC AIN0 ... GND -> GND`

## Example code
```python
import smbus2

bus = smbus2.SMBus(1)                          # I2C bus 1
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
volts = raw / 255 * 3.3                        # number to volts
print("UV index", round(volts / 0.1, 1))       # 0.1 V per index
```
Move the **UV index** slider and rerun to see the number follow.

## In Circuitville
Set the **UV index** (0-11). OUT = 0.1 V x index, independent of VCC (2.5-5 V supply). Visible light and the sensor's response curve to different UV wavelengths are not simulated.

## Common mistakes
- **Reading always 0 indoors.** Normal: windows block most UV. Try it outside.
- **The ADC's range is wasted.** OUT is only 0-1.1 V; the 8-bit ADC then gives coarse results. A higher-resolution ADC (`components/ads1115_adc`) gives finer steps.
- **Wired to a GPIO.** It is an analog signal and a GPIO cannot read it.
- **Missing common GND.**
- **Treating the number as exact.** It is an approximation.

## Safety and real-life notes
This sensor gives a rough guide, not a medical measurement. Never look at UV sources directly. The window of the sensor must be clean and face the sky.

## Try next
- Print the UV index.
- Turn on a red LED above index 6.
- Add a message ("low", "moderate", "high") for ranges.
- Log values with a timestamp.
