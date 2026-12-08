# Alcohol sensor (MQ-3)

**What it is.** A **tin-oxide gas sensor** for ethanol vapour, the heart of a breathalyser. A small heater keeps the tin-oxide surface hot; when alcohol vapour touches it, its electrical resistance drops. Think of it as an electronic nose that is good at one smell. Real sensors need a warm-up (a few minutes) before the readings mean anything.

**What it's for.**
- A breathalyser demo (not for real testing).
- Detecting alcohol vapour in a closed box or a lab.
- A "is it a hand sanitiser spill?" alarm.

## How it works
The sensor is a resistor that falls when it meets alcohol vapour. A voltage divider on the module turns that into a voltage (see `concepts/voltage-dividers`). The module offers two outputs:
- **AO** (analog): a voltage that rises with the alcohol level.
- **DO** (digital): from an LM393 comparator. A small trimmer sets the threshold; DO goes LOW when alcohol passes it.

Worked example in Circuitville: the slider range is 0-5 mg/L. The default `threshold` is 50 %, which is **2.5 mg/L**. Below that DO is HIGH; above it DO is LOW. AO starts at 0.05 × VCC and rises in a straight line.

The Pi cannot read analog voltages directly, so AO goes through an ADC (see `concepts/analog-inputs`). See also `concepts/digital-sensors`.

## Pins and legs
- **VCC**: power for the heater and electronics. Connect to 5 V.
- **GND**: ground. Connect to a Pi GND pin.
- **AO (analog)**: analog output, to an ADC input (for example AIN0 of `components/pcf8591`). Voltage rises with alcohol.
- **DO (digital)**: digital output, to a GPIO. Active LOW: LOW means "above the trimmer setting".

## Wiring
- **Step 1:** VCC to 5 V and GND to GND.
- **Step 2:** DO to GPIO17.
- **Step 3 (optional):** AO to an ADC input, with the ADC on I2C (SDA to GPIO2, SCL to GPIO3).
- **Step 4:** on real hardware, divide a 5 V AO or DO down before a 3.3 V input, for example 10 kΩ in series and 18 kΩ to GND (see `concepts/3v3-vs-5v`).

```
5V -> VCC    GND -> GND    DO -> GPIO17    AO -> ADC AIN0
```

## Example code
```python
from gpiozero import DigitalInputDevice

sensor = DigitalInputDevice(17, pull_up=None, active_state=False)   # DO is active LOW
print('triggered' if sensor.is_active else 'not triggered')       # triggered = alcohol above the trimmer
```

For the analog value read AO through the ADC:

```python
import smbus2

bus = smbus2.SMBus(1)
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
print(raw / 255 * 3.3, "V")                   # more alcohol = higher voltage
```
Raise the **Alcohol in the air** slider and the voltage should rise.

## In Circuitville
Move the **Alcohol in the air** slider. AO rises with the alcohol level (the real response is logarithmic; Circuitville uses a straight line from 0.05 x VCC upwards). The slider range is 0-5 mg/L. DO is active LOW: it goes LOW when the level is above the trimmer setting (% of the slider range). The trimmer is the `threshold` parameter (0-100 % of the slider range, default 50). The module is a LM393 comparator board; it outputs VCC on DO, so keep it on 3V3 when it drives a GPIO. The heater needs 5 V: on 3.3 V Circuitville shows a warning and the sensor barely reacts. A 5 V AO must be divided down before a 3.3 V ADC. Warm-up and heater cycling are NOT simulated: readings are valid immediately.

## Common mistakes
- **Barely reacts.** The module is on 3.3 V. The heater needs 5 V.
- **DO never changes.** The `threshold` is too high or too low. Change it.
- **Active-LOW confusion.** DO LOW means alcohol detected.
- **Direct 5 V AO into the ADC** on real hardware. Divide it down.
- **Taking early readings on real hardware.** Wait for warm-up.

## Safety and real-life notes
- The heater runs hot. Keep it away from flammable vapour: alcohol vapour is flammable!
- A hobby MQ-3 is not accurate enough for any legal or safety decision about driving.
- It also reacts to other gases (such as hand sanitiser, perfume or smoke).

## Try next
- Print AO while you move the slider.
- Find the slider value where DO flips.
- Light a red LED when DO goes LOW and a green one otherwise.
- Raise `threshold` to make the alarm less sensitive.
