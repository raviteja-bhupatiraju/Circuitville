# Soil moisture sensor (YL-69 / LM393)

**What it is.** Two prongs you push into the soil plus a small comparator board. Wet soil conducts electricity better than dry soil, so the resistance between the prongs falls as the soil gets wetter. A *comparator* is a chip that compares two voltages and says "higher" or "lower". Think of a plant's thirst meter.

**What it's for.** Automatic plant watering (pair it with `components/water_pump`), a "please water me" LED, a garden dashboard.

## How it works
The probe is just a resistor whose value depends on how much water is between the prongs. The board puts it in a voltage divider (see `concepts/voltage-dividers`), so the voltage on **AO** changes with moisture. This is an *analog* signal: any value between 0 V and VCC.

On the board, the **LM393** comparator compares that voltage with a reference you set with the little screw (the *trimmer*). If the soil is wetter than the trimmer setting, **DO** goes LOW; if drier, it goes HIGH. This is a *digital* yes/no signal.

Worked example with VCC = 3.3 V: dry soil gives AO about 3.3 V, soaked soil about 30 % of that, roughly 1.0 V. Note: **wetter means lower AO**, the opposite of what many people expect.

## Pins and legs
- **VCC**: power. Connect to 3V3 (the module outputs VCC on DO, so 3V3 keeps the GPIO safe).
- **AO (analog)**: analog output. To an ADC input such as `components/pcf8591` AIN0 or `components/ads7830`. Optional.
- **DO (digital)**: the yes/no output. To a GPIO pin. Optional.
- **GND**: ground.

## Wiring
- **Step 1:** VCC to 3V3, GND to GND.
- **Step 2 (yes/no):** DO to GPIO17.
- **Step 3 (analog value):** AO to the ADC's AIN0, ADC on the I2C pins (`concepts/i2c`).

`3V3 -> VCC`, `DO -> GPIO17`, `AO -> ADC AIN0`, `GND -> GND`

## Example code
```python
from gpiozero import DigitalInputDevice

# DO is active LOW: it goes LOW when the soil is wet enough
sensor = DigitalInputDevice(17, pull_up=None, active_state=False)
print('triggered' if sensor.is_active else 'not triggered')
```
For the analog value read AO through the ADC:

```python
import smbus2

bus = smbus2.SMBus(1)                          # I2C bus 1
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
print(raw / 255 * 3.3, "V")                    # lower voltage = wetter soil
```

## In Circuitville
Move the **Soil moisture** slider (0-100 %, default 30). AO is about VCC when the soil is dry and falls to roughly 30 % of VCC when it is soaked (the usual board: wetter means a LOWER AO). DO is active LOW: it goes LOW when the soil is wetter than the trimmer setting and HIGH while it is drier. The trimmer is the `threshold` parameter (0-100 % of the slider range, default 50). The module is a LM393 comparator board; it outputs VCC on DO, so keep it on 3V3 when it drives a GPIO. Boards differ; some invert AO. The corrosion of the probe over time is not simulated.

## Common mistakes
- **Reading goes the "wrong way".** Wetter = lower AO. That is normal.
- **DO never changes.** Adjust the trimmer (`threshold`) so it lies between your dry and wet readings.
- **Using AO on a GPIO.** The Pi has no analog inputs; use an ADC.
- **Powering from 5 V and wiring DO to a GPIO.** DO then outputs 5 V, too much for the GPIO (`concepts/3v3-vs-5v`).
- **Forgetting the common GND** between the ADC, the sensor and the Pi.

## Safety and real-life notes
Real probes corrode quickly because current flows through wet soil. Power the sensor only when you take a reading (use a GPIO as the supply, if you like) and the probe will last longer.

## Try next
- Print "dry" or "wet" using DO only.
- Print a percentage from AO and a calibration of your own (dry = 0 %, wet = 100 %).
- Turn on an LED when the soil is dry.
- Run a `components/water_pump` for 3 seconds when it is dry (with a transistor and a diode).
