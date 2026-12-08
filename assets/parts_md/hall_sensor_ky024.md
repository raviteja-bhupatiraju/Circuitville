# Linear Hall magnetic sensor (KY-024)

**What it is.** A module that senses magnets. Inside is a **Hall element** (a linear 49E sensor), a tiny chip that makes a voltage depending on the magnetic field passing through it. It reports how strong the field is and which pole (north or south) faces it. Think of a compass that gives you a number. A comparator board (LM393) adds a digital output.

**What it's for.** Detecting a magnet on a door, counting wheel turns with a magnet on the rim, a contactless knob, or a magnetic "lock" for a toy box.

## How it works
- With no magnet, the analog output **AO** sits at half of VCC.
- A north pole raises AO. A south pole lowers it.
- The comparator turns that into **DO**, which is active-LOW: it goes LOW when the field is strong enough.

Example at 5 V: AO sits at 2.5 V and moves about 14 mV per mT (millitesla, a unit of field strength). A +50 mT north pole adds about 0.7 V, so AO is about 3.2 V. A -50 mT south pole gives about 1.8 V.

## Pins and legs
- **VCC** (power in): 3V3.
- **GND** (ground).
- **DO (digital)** (output): LOW when the field is strong enough. Connect to a GPIO.
- **AO (analog)** (output): connect to an ADC input such as `components/pcf8591` (AIN0) or `components/ads7830` (`concepts/analog-inputs`).

## Wiring
- **Step 1:** `VCC -> 3V3`, `GND -> GND`.
- **Step 2:** `DO -> GPIO17` for a yes/no answer.
- **Step 3:** `AO ->` an ADC input for the analog value. The Pi has no analog inputs, so use DO alone if you only need yes/no.

```
3V3 -> VCC     GND -> GND     DO -> GPIO17     AO -> ADC
```

## Example code
```python
from gpiozero import DigitalInputDevice

# DO is active LOW, so we tell gpiozero that LOW means "active"
sensor = DigitalInputDevice(17, pull_up=None, active_state=False)
print('triggered' if sensor.is_active else 'not triggered')
```

For the analog value read AO through the ADC:

```python
import smbus2                                  # I2C library

bus = smbus2.SMBus(1)                          # open I2C bus 1
raw = bus.read_byte_data(0x48, 0x40 | 0)       # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
print(raw / 255 * 3.3, "V")                    # about half of VCC with no magnet
```

## In Circuitville
Move the **Magnet field** slider. AO sits at VCC / 2 with no magnet and moves about 14 mV per mT at 5 V (scaled with VCC): north pole raises it, south pole lowers it. The field slider runs from -50 mT (S) to +50 mT (N). DO is active LOW: it goes LOW when the field magnitude, either pole, is at least the trimmer setting (% of 50 mT). The trimmer is the `threshold` parameter (0-100 % of the slider range, default 50). The module is a LM393 comparator board; it outputs VCC on DO, so keep it on 3V3 when it drives a GPIO. Simplified: a real KY-024 compares AO against one threshold, so it reacts to one pole only; Circuitville reacts to both so you can try either magnet orientation.

## Common mistakes
- **DO read backwards.** LOW means "magnet found".
- **5 V into a GPIO.** DO outputs VCC, so keep VCC at 3V3 (`concepts/3v3-vs-5v`).
- **Expecting AO at 0 V with no magnet.** It rests at half of VCC.
- **Wrong ADC address** (0x48 for the PCF8591).
- **Magnet too far away.** The field falls off quickly with distance.

## Safety and real-life notes
Strong magnets can pinch fingers and wipe cards. Keep them away from phones, bank cards and hard drives. A real KY-024 reacts to one pole only.

## Try next
- Set the field to +30, then -30, and compare AO.
- Change `threshold` to 20 and see DO react earlier.
- Count how many times DO goes LOW.
- Light an LED only for a north pole, using AO.
