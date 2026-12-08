# Air quality sensor (MQ-135)

**What it is.** A **tin-oxide gas sensor** with a built-in heater. When certain gases touch the hot tin-oxide surface, its electrical resistance changes. It reacts to CO2, ammonia, benzene, alcohol and smoke. Think of it as an electronic nose that does not name the smell, it only tells you "the air is getting worse". Real sensors need a warm-up (about 24 hours for the first burn-in, then a few minutes) before the readings mean anything.

**What it's for.**
- A room air-quality monitor that warns when the air gets stuffy.
- A smoke or fumes alarm demo.
- A "open the window" reminder using a buzzer or LED.

## How it works
The sensing element is a resistor that gets smaller when polluted air touches it. A small heater keeps it hot (it needs 5 V for this). A voltage divider on the module turns the resistance into a voltage you can measure (see `concepts/voltage-dividers`).

The module gives two outputs:
- **AO** (analog): a voltage that rises with pollution.
- **DO** (digital): a yes/no from an LM393 comparator. A trimmer sets the threshold. DO goes LOW when the gas level is above the setting.

Worked example in Circuitville: the slider range is 0-1000 ppm. The default `threshold` is 50 %, which is **500 ppm**. Below 500 ppm DO is HIGH; above it DO goes LOW. AO is a straight line from 0.05 × VCC upwards, so on a 5 V supply the quiet level is about 0.25 V.

The Pi has no analog inputs, so AO goes through an ADC (see `concepts/analog-inputs`). See also `concepts/digital-sensors`.

## Pins and legs
- **VCC**: power for the heater and electronics. Connect to 5 V.
- **GND**: ground. Connect to a Pi GND pin.
- **AO (analog)**: analog output, to an ADC input (for example AIN0 of `components/pcf8591`). Voltage rises with pollution.
- **DO (digital)**: digital output, to a GPIO. Active LOW: LOW means "gas level above the trimmer setting".

## Wiring
- **Step 1:** VCC to the Pi 5 V pin (the heater needs 5 V) and GND to GND.
- **Step 2:** DO to GPIO17 for a yes/no.
- **Step 3 (optional):** AO to an ADC input, with the ADC on I2C (SDA to GPIO2, SCL to GPIO3).
- **Step 4:** on real hardware, a 5 V AO or DO must be divided down before it reaches a 3.3 V pin. Use two resistors, for example 10 kΩ from the signal to the input and 18 kΩ from the input to GND (see `concepts/3v3-vs-5v`).

```
5V -> VCC    GND -> GND    DO -> GPIO17    AO -> ADC AIN0
```

## Example code
```python
from gpiozero import DigitalInputDevice

sensor = DigitalInputDevice(17, pull_up=None, active_state=False)   # DO is active LOW
print('triggered' if sensor.is_active else 'not triggered')       # triggered = gas above the trimmer
```

For the analog value read AO through the ADC:

```python
import smbus2

bus = smbus2.SMBus(1)
raw = bus.read_byte_data(0x48, 0x40 | 0)      # PCF8591 powered from 3V3: 0-255 means 0-3.3 V
print(raw / 255 * 3.3, "V")                   # a higher voltage = dirtier air
```
Move the pollution slider and the voltage should rise.

## In Circuitville
Move the **Air pollution (CO2-equivalent)** slider. AO rises with the pollution (the real response is logarithmic; Circuitville uses a straight line from 0.05 x VCC upwards). The slider range is 0-1000 ppm. DO is active LOW: it goes LOW when the level is above the trimmer setting (% of the slider range). The trimmer is the `threshold` parameter (0-100 % of the slider range, default 50). The module is a LM393 comparator board; it outputs VCC on DO, so keep it on 3V3 when it drives a GPIO. The heater needs 5 V: on 3.3 V Circuitville shows a warning and the sensor barely reacts. A 5 V AO must be divided down before a 3.3 V ADC. Warm-up and heater cycling are NOT simulated: readings are valid immediately.

## Common mistakes
- **Barely reacts.** The module is powered from 3.3 V. The heater needs 5 V.
- **DO is always HIGH or always LOW.** The `threshold` is at the wrong end of the range. Move the trimmer.
- **Reading goes the wrong way.** DO is active LOW: LOW means gas detected.
- **AO damages the ADC** on real hardware: with a 5 V supply it can reach 5 V. Divide it down.
- **Trusting numbers right after power-up.** On a real sensor, wait for warm-up.

## Safety and real-life notes
- The heater gets hot (around 150 mA at 5 V). Do not touch it and do not use it near flammable gases.
- It cannot tell gases apart, so "CO2-equivalent" is only a rough guess.
- It is a hobby sensor, not a certified safety alarm.

## Try next
- Print AO while moving the slider.
- Find the slider value where DO flips; then change `threshold` and repeat.
- Light an LED when DO says the air is bad.
- Add a buzzer for a "window open" alarm.
