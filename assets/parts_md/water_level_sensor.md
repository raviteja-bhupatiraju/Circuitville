# Water level sensor

**What it is.** A strip of parallel exposed traces. The deeper it sits in water, the more traces are bridged, and the higher its output voltage. Analog only: no comparator. Think of a dipstick for a tank.

**What it's for.** A tank or aquarium level gauge, a "bucket is full" warning, a plant-watering reservoir monitor, a leak detector.

## How it works
Water conducts a little electricity. The strip has many bare copper traces side by side. When water covers a part of it, current can pass between the traces through the water, and the strip's resistance falls. The more of the strip is covered, the lower the resistance.

The board turns that into a voltage on **S** (`concepts/voltage-dividers`): about 0 V dry, rising with depth. At 40 mm (fully covered) it is about **half of VCC**, so about 1.65 V on a 3.3 V supply.

This is an analog signal, any value in between, so you need an ADC (`concepts/analog-inputs`).

Worked example: at 20 mm deep, S is roughly 0.8 V (about a quarter of VCC), so the ADC reads about 64 out of 255.

## Pins and legs
- **S**: the analog signal. Data flows from the sensor to the ADC. Connect to an ADC input such as `components/pcf8591` AIN0 (or `components/ads7830`).
- **+**: power. Connect to 3V3.
- **−**: ground.

## Wiring
- **Step 1:** `+` to 3V3, `-` to GND.
- **Step 2:** S to the ADC's AIN0.
- **Step 3:** The ADC on the I2C pins (`concepts/i2c`).

`3V3 -> + ... S -> ADC AIN0 ... GND -> -`

## Example code
```python
import smbus2

bus = smbus2.SMBus(1)                          # I2C bus 1
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
print(raw / 255 * 3.3, "V")                    # a higher voltage means deeper water
```

## In Circuitville
Set **Water depth on the strip** (0-40 mm). S rises with depth: about 0 V dry and 0.5 x VCC fully covered. Not calibrated: real strips vary a lot; do not leave them powered in water for long (the traces corrode).

## Common mistakes
- **Reading doesn't change.** S is not connected to the ADC, or the strip isn't in water.
- **The reading drifts over time.** Corrosion of the traces. Power it only when measuring.
- **Expecting an exact depth.** It is uncalibrated; measure your own dry and full values.
- **Connecting S to a GPIO.** It cannot read analog.
- **Putting the electronics in the water.** Only the strip with the traces goes in.

## Safety and real-life notes
Keep the board dry and above the water. Use only clean water; salty water conducts much more and gives a different reading. Do not use it with mains-powered equipment nearby.

## Try next
- Print the voltage in the code above.
- Turn the voltage into a depth in millimetres using your own two calibration points.
- Light an LED when the water falls below a limit.
- Run the `components/water_pump` until the level is high enough.
