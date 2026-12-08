# Line tracker / IR reflective sensor (TCRT5000)

**What it is.** An infrared LED and a **phototransistor** (a light-sensitive switch) side by side, looking at the ground. The LED shines IR light down, and the phototransistor measures how much bounces back. White or shiny surfaces reflect a lot of IR, black ones almost none: ideal for line-following robots. Think of a torch and a light meter that only look at what is directly below.

**What it's for.**
- Line-following robots.
- Detecting the edge of a table so a robot does not fall off.
- Counting stripes on a wheel or marks on a moving belt.

## How it works
The module has two outputs from the same sensor:
- **AO** (analog out): a voltage that changes smoothly with reflectivity. It falls as the surface gets more reflective.
- **DO** (digital out): a yes/no signal made by a **comparator** (an LM393 chip that compares two voltages). A small knob (the **trimmer**) sets the threshold. If the surface is more reflective than the trimmer setting, DO goes LOW; otherwise it goes HIGH.

Worked example with a 3.3 V supply: over a black line AO is about VCC = 3.3 V, over a white floor it is about 0.1 × VCC = 0.33 V. An 8-bit ADC would show roughly 255 on black and 26 on white. DO would be HIGH over the line and LOW over the floor.

The Pi has no analog inputs, so AO goes to an ADC (see `concepts/analog-inputs`). DO alone is enough for a yes/no "is there a line?" question (see `concepts/digital-sensors`).

## Pins and legs
- **VCC**: power. Connect to 3V3.
- **AO (analog)**: analog output, to an ADC input (for example AIN0 of `components/pcf8591`). Voltage is high over black, low over white.
- **DO (digital)**: digital output, to a GPIO. LOW over a reflective surface above the trimmer setting, HIGH over black. It outputs VCC when high, so keep VCC at 3V3.
- **GND**: ground. Connect to a Pi GND pin.

## Wiring
- **Step 1:** VCC to 3V3 and GND to GND.
- **Step 2:** DO to GPIO17 (for a yes/no).
- **Step 3 (optional):** AO to the ADC's AIN0, and the ADC on I2C (SDA to GPIO2, SCL to GPIO3).

```
3V3 -> VCC    GND -> GND    DO -> GPIO17    AO -> ADC AIN0
```

## Example code
```python
from gpiozero import DigitalInputDevice

sensor = DigitalInputDevice(17, pull_up=None, active_state=False)   # DO is active LOW
print('triggered' if sensor.is_active else 'not triggered')       # triggered = over a reflective surface
```

For the analog value read AO through the ADC:

```python
import smbus2

bus = smbus2.SMBus(1)
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
print(raw / 255 * 3.3, "V")                   # turn the number into volts
```
Move the **Surface reflectivity** slider and watch the voltage and the digital output change.

## In Circuitville
Move the **Surface reflectivity** slider (0-100 %, default 80). AO falls as the surface gets more reflective (VCC over black, about 0.1 x VCC over white). DO is LOW over a reflective (white) surface above the trimmer setting and HIGH over black. The trimmer is the `threshold` parameter (0-100 % of the slider range, default 50). The module is a LM393 comparator board; it outputs VCC on DO, so keep it on 3V3 when it drives a GPIO. Sunlight and distance to the surface (best at 2-10 mm) are not simulated; reflectivity is the only input.

## Common mistakes
- **Digital output always the same.** The `threshold` is too far to one side. Move it close to where your surface values change.
- **Reading works backwards.** DO is LOW over *white*, HIGH over black; your code may assume the opposite.
- **Wired to 5 V.** DO then outputs 5 V and can damage a 3.3 V GPIO. Use 3V3.
- **AO straight to a GPIO.** The Pi cannot read analog values. Use an ADC.
- **Sensor too far from the surface** on real hardware: it only works within about 2-10 mm.

## Safety and real-life notes
- Bright sunlight contains IR and confuses these sensors outdoors.
- The best distance is a few millimetres. Mount it low and fixed.
- A shiny black surface may reflect more than expected; test your line material.

## Try next
- Print `sensor.is_active` while moving the slider.
- Change `threshold` and find the slider value where DO flips.
- Read AO and print the voltage.
- Use two sensors, one each side of the line, to steer a robot.
