# Photoresistor module (LM393)

**What it is.** A light-dependent resistor (LDR) on a small board with a comparator chip and a trimmer screw. An LDR is like a gate whose width depends on brightness: brighter light means lower resistance. The board turns that into two outputs: a smooth voltage (AO) and a simple yes/no (DO).

**What it's for.** Automatic night lights, "is it dark?" detectors, solar trackers, day/night counters. Use DO for a simple threshold, AO when you want to know *how* bright. See `concepts/digital-sensors` and `concepts/analog-inputs`.

## How it works
- The LDR sits in a voltage divider with a 10 kΩ resistor to ground (`concepts/voltage-dividers`).
- In the dark the LDR resistance is large, so AO is near VCC. In bright light it drops, so AO falls. **AO falls as it gets brighter.**
- An LM393 comparator checks AO against the trimmer's setting. When the light passes the threshold, DO changes and the board's LED lights.

Worked example: with VCC = 3.3 V, AO is about 0.95 × 3.3 ≈ 3.1 V in the dark and about 0.1 × 3.3 ≈ 0.33 V in bright light.

## Pins and legs
- **VCC:** power, connect to 3V3.
- **AO (analog):** output voltage, falls as light increases. Connect to an ADC input.
- **DO (digital):** output, goes LOW when the light is above the trimmer setting. Connect to a GPIO.
- **GND:** connect to GND.

## Wiring
- **Step 1:** VCC to 3V3 and GND to GND.
- **Step 2:** DO to GPIO17 for a yes/no reading.
- **Step 3:** AO to an ADC such as `components/pcf8591` (AIN0) or `components/ads7830`. The Pi has no analog inputs.
- **Step 4:** Keep the module on 3V3 when DO feeds a GPIO, since DO outputs VCC (`concepts/3v3-vs-5v`).

```
VCC -> 3V3   GND -> GND   DO -> GPIO17   AO -> PCF8591 AIN0
```

## Example code
```python
from gpiozero import DigitalInputDevice

sensor = DigitalInputDevice(17, pull_up=None, active_state=False)   # DO is active LOW
print('triggered' if sensor.is_active else 'not triggered')
```

For the analog value read AO through the ADC:

```python
import smbus2

bus = smbus2.SMBus(1)
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
print(raw / 255 * 3.3, "V")
```
You should see "triggered" when bright and a voltage that drops when you raise the light.

## In Circuitville
Move the **Light** slider. The LDR sits in a divider with 10 k to ground as on the common blue board, so AO FALLS as it gets brighter (about 0.95 x VCC in the dark, 0.1 x VCC in bright light). DO is active LOW: it goes LOW when the light is above the trimmer setting (the board's LED lights up). The trimmer is the **threshold** parameter (0-100 % of the slider range, default 50). The module is a LM393 comparator board; it outputs VCC on DO, so keep it on 3V3 when it drives a GPIO.

## Common mistakes
- **Reading it backwards:** AO falls with more light and DO is active LOW.
- **Powering from 5 V:** DO then outputs 5 V into a 3.3 V GPIO.
- **Wiring AO straight to a GPIO:** the Pi can't measure analog values; use an ADC.
- **Floating DO:** if nothing is connected, the reading is random (`concepts/floating-input`).
- **Missing common GND** with the ADC.

## Safety and real-life notes
- Real LDRs react slowly (tens of milliseconds) and vary between parts.
- The trimmer sets the real-world threshold; turn it with a small screwdriver.

## Try next
- Change **threshold** to 20 and 80 and note when DO flips.
- Turn on an LED when it gets dark.
- Print the AO voltage and plot how it changes.
- Compare with the bare `components/ldr`.

## Key words
- **LDR:** light-dependent resistor.
- **Comparator:** a chip that says "above" or "below" a set level.
- **Threshold:** the level where DO flips.
