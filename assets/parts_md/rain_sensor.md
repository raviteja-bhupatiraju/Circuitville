# Rain sensor (raindrop board)

**What it is.** A plate covered in bare, interleaved copper traces, like two combs with their teeth meshed but not touching. Raindrops land on the plate and bridge the traces, letting a tiny current pass. The more water, the lower the resistance. A small comparator board reads this and gives you two outputs: AO (a smooth voltage) and DO (a yes/no).

**What it's for.** Automatic window closers, plant-watering alerts, weather stations, rain warnings, or "wipers on" projects.

## How it works
- A dry plate has almost infinite resistance between the traces, so AO sits at VCC.
- Water makes a path between the traces and the resistance falls, so AO falls too (**wetter means a lower voltage**).
- An LM393 comparator on the board compares AO with a level you set by the trimmer. When the plate is wetter than that level, DO goes LOW and the board's LED lights.
- See `concepts/digital-sensors` and `concepts/analog-inputs`.

Worked example: with VCC = 3.3 V, a dry plate gives AO = 3.3 V. A soaked plate gives about 10 % of VCC, so AO ≈ 0.33 V.

## Pins and legs
- **VCC:** power, connect to 3V3.
- **AO (analog):** voltage output, falls as wetness rises. Connect to an ADC input.
- **DO (digital):** goes LOW when the plate is wetter than the trimmer setting. Connect to a GPIO.
- **GND:** connect to GND.

## Wiring
- **Step 1:** VCC to 3V3 and GND to GND.
- **Step 2:** DO to GPIO17 for a yes/no.
- **Step 3:** AO to an ADC such as `components/pcf8591` (AIN0) or `components/ads7830`. The Pi has no analog inputs.
- **Step 4:** Keep it on 3V3: DO outputs VCC and must not exceed 3.3 V going into a GPIO (`concepts/3v3-vs-5v`).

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
You should see "triggered" when the plate is wet enough, and an analog voltage that drops as you add water.

## In Circuitville
Move the **Rain on the plate** slider. AO is VCC on a dry plate and falls to about 10 % of VCC when the plate is soaked. DO is active LOW: it goes LOW once the plate is wetter than the trimmer setting. The trimmer is the **threshold** parameter (0-100 % of the slider range, default 50). The module is a LM393 comparator board; it outputs VCC on DO, so keep it on 3V3 when it drives a GPIO.

## Common mistakes
- **Reading it backwards:** more water means a lower AO and a LOW DO.
- **AO wired straight to a GPIO:** the Pi cannot read analog values; use an ADC.
- **Powered from 5 V into a 3.3 V pin.**
- **DO unconnected:** the input floats (`concepts/floating-input`).
- **Missing common GND** with the ADC.

## Safety and real-life notes
- Water and electricity: keep the electronics (the comparator board) dry. Only the plate should get wet.
- The copper traces corrode over time if powered constantly; switch the sensor on only when reading.

## Try next
- Change **threshold** to 20 or 80 and see when DO flips.
- Light a warning LED when it rains.
- Print the AO voltage once a second.
- Sound a buzzer (`components/buzzer_active`) as an alert.

## Key words
- **Comparator:** a chip that says whether a voltage is above or below a set level.
- **Trimmer:** a tiny screw-adjusted resistor.
- **Active LOW:** the signal means "yes" when it is LOW.
