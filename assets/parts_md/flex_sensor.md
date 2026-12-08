# Flex sensor (2.2 inch)

**What it is.** A thin plastic strip whose electrical resistance goes **up** when you bend it. Resistance is how hard a part makes it for current to flow (see `concepts/ohms-law`). Think of a garden hose: kink it and less water flows. Bending the strip "kinks" the current in the same way. It has two legs and no polarity.

**What it's for.** Data gloves that detect finger bending, robot joints that sense their angle, a bend-triggered game controller, or a wearable that notices posture.

## How it works
- The strip is coated with a special ink. When straight, the ink gives a certain resistance. When bent, tiny cracks make the path longer and the resistance rises.
- The Pi cannot measure resistance directly. So you build a **voltage divider** (`concepts/voltage-dividers`): the flex sensor and a fixed resistor in series. The voltage between them changes as the sensor bends.
- An ADC (`concepts/analog-inputs`) turns that voltage into a number the Pi can read.

Worked example: a flat sensor is 25 kΩ. With a 47 kΩ resistor to GND and 3.3 V on top:
- Flat: V = 3.3 × 47 / (25 + 47) = 2.15 V.
- Bent to 90°: the sensor is 100 kΩ, so V = 3.3 × 47 / (100 + 47) = 1.06 V.

The voltage drops as you bend, and the ADC number drops with it.

## Pins and legs
- **A** (passive): one end of the strip. Connect to 3V3.
- **B** (passive): the other end. Connect to the ADC input and to the 47 kΩ resistor.

Either way round works.

## Wiring
- **Step 1:** `3V3 -> A`.
- **Step 2:** `B ->` the ADC input (for example AIN0 of `components/pcf8591`).
- **Step 3:** From `B`, add a 47 kΩ resistor (`components/resistor`) to GND. It is the other half of the divider. Without it the input floats and the reading is meaningless.
- **Step 4:** Connect the ADC to the Pi over I2C (`concepts/i2c`).

```
3V3 -> flex sensor -> ADC input -> 47 k -> GND
```

## Example code
```python
import smbus2                                   # library to talk over I2C

bus = smbus2.SMBus(1)                           # open the Pi's I2C bus 1
raw = bus.read_byte_data(0x48, 0x40 | 0)        # read channel 0 of the PCF8591 (address 0x48)
v = raw / 255 * 3.3                             # 0-255 means 0-3.3 V
print(round(v, 2), "V")                         # lower voltage = more bend
```
Expect about 2.15 V when flat, and less as you increase the bend.

## In Circuitville
Set the **Bend angle** (0-90°). R = flat resistance × (1 + 3 × angle / 90): 25 kΩ flat and 100 kΩ at 90° (the `flat_ohms` parameter sets the flat value, default 25000). Bending the other way and hysteresis are not simulated.

## Common mistakes
- **No fixed resistor.** The reading is meaningless. Add the 47 kΩ to GND.
- **Wrong ADC address.** If the read fails, check the address (0x48 for the PCF8591).
- **Divider on 5 V into a 3.3 V ADC.** Keep the whole circuit on 3V3.
- **Expecting an exact angle.** The ink is not precise. Note the voltage when flat and at full bend, and map between them.

## Safety and real-life notes
The strip is fragile. Do not bend it sharply at the base, and do not solder directly to the legs (heat damages the ink); use a connector. Real sensors drift and show hysteresis: the reading differs depending on whether you are bending or releasing.

## Try next
- Change `flat_ohms` to 20000 and see how the voltage moves.
- Print "bent" when the voltage is below 1.5 V.
- Map the voltage to a number from 0 to 90 to estimate the angle.
- Use the angle to drive a servo (`components/sg90_servo`).

## Key words
- **Resistance:** how strongly a part opposes current, in ohms (Ω).
- **Voltage divider:** two resistors in series that make a smaller voltage.
- **ADC:** a chip that turns a voltage into a number.
