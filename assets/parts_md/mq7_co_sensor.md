# Carbon monoxide sensor (MQ-7)

**What it is.** A **tin-oxide gas sensor** tuned for carbon monoxide (CO), a poisonous gas with no smell. A small heater keeps the surface hot and CO changes its electrical resistance. Its heater is meant to alternate between 5 V and 1.4 V. Real sensors need a warm-up (tens of seconds per heater cycle and a long burn-in) before the readings mean anything.

**What it's for.**
- Learning how a gas alarm works.
- Detecting exhaust or fumes in a model garage.
- A demo project that raises an alarm when the CO level passes a limit.

## How it works
The sensor is a resistor that falls when CO touches it. A voltage divider on the module converts that into a voltage (see `concepts/voltage-dividers`). The module provides:
- **AO** (analog): a voltage that rises with CO.
- **DO** (digital): from an LM393 comparator, with a trimmer for the threshold. DO goes LOW when CO is above the threshold.

The real MQ-7 needs a heater cycle: 5 V for about 60 seconds, then 1.4 V for about 90 seconds. It reads CO at the low-voltage phase. Circuitville does **not** simulate this.

Worked example in Circuitville: the slider range is 0-1000 ppm (default 20 ppm, clean air). The default `threshold` is 50 %, which is **500 ppm**. Above 500 ppm DO goes LOW. AO is a straight line from 0.05 × VCC upwards. The Pi cannot read analog voltages, so AO goes through an ADC (see `concepts/analog-inputs`; also `concepts/digital-sensors`).

## Pins and legs
- **VCC**: power for the heater and electronics. Connect to 5 V.
- **GND**: ground. Connect to a Pi GND pin.
- **AO (analog)**: analog output, to an ADC input (for example AIN0 of `components/pcf8591`). Voltage rises with CO.
- **DO (digital)**: digital output, to a GPIO. Active LOW.

## Wiring
- **Step 1:** VCC to 5 V and GND to GND.
- **Step 2:** DO to GPIO17.
- **Step 3 (optional):** AO to an ADC input, with the ADC on I2C (SDA to GPIO2, SCL to GPIO3).
- **Step 4:** on real hardware, divide a 5 V AO or DO down before a 3.3 V input (see `concepts/3v3-vs-5v`).

```
5V -> VCC    GND -> GND    DO -> GPIO17    AO -> ADC AIN0
```

## Example code
```python
from gpiozero import DigitalInputDevice

sensor = DigitalInputDevice(17, pull_up=None, active_state=False)   # DO is active LOW
print('triggered' if sensor.is_active else 'not triggered')       # triggered = CO above the trimmer
```

For the analog value read AO through the ADC:

```python
import smbus2

bus = smbus2.SMBus(1)
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
print(raw / 255 * 3.3, "V")                   # more CO = higher voltage
```
Raise the **Carbon monoxide** slider and the voltage should rise.

## In Circuitville
Move the **Carbon monoxide** slider. AO rises with the CO level (the real response is logarithmic; Circuitville uses a straight line from 0.05 x VCC upwards). The slider range is 0-1000 ppm. DO is active LOW: it goes LOW when the level is above the trimmer setting (% of the slider range). The trimmer is the `threshold` parameter (0-100 % of the slider range, default 50). The module is a LM393 comparator board; it outputs VCC on DO, so keep it on 3V3 when it drives a GPIO. The heater needs 5 V: on 3.3 V Circuitville shows a warning and the sensor barely reacts. A 5 V AO must be divided down before a 3.3 V ADC. Warm-up and heater cycling are NOT simulated: readings are valid immediately.

## Common mistakes
- **No reaction.** The module is on 3.3 V. The heater needs 5 V.
- **DO stays HIGH.** The `threshold` is too high for the slider value. Lower it.
- **Wrong logic.** DO is active LOW; LOW means detected.
- **Direct 5 V AO into an ADC** on real hardware. Divide it down.
- **Trusting the sensor right away.** Real MQ-7 chips need a long burn-in.

## Safety and real-life notes
- **This is not a safety device.** A hobby MQ-7 must never be your only protection against CO. Use a certified CO alarm at home.
- The heater runs hot and needs the cycling of 5 V / 1.4 V to read properly; a plain 5 V supply gives rough readings.
- It reacts to other gases too (hydrogen, alcohol).

## Try next
- Print AO and move the slider.
- Find where DO flips, then change `threshold`.
- Turn on an LED when CO is above the limit.
- Add a buzzer for an alarm, and a reset button.
