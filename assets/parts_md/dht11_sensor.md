# Temperature + humidity sensor (DHT11)

**What it is.** The blue DHT11: it measures temperature (0-50 °C) and **humidity** (how much water vapour is in the air, 20-90 %) and sends both on a **single data wire**. Inside are a humidity element and a thermistor, plus a tiny chip that turns them into digital numbers. It is cheaper and less precise than the DHT22 (`components/dht22`): whole degrees and whole percent only.

**What it's for.** Room thermometers, greenhouse or plant-box monitors, a weather station, a "dry air" alert.

## How it works
- Your Pi sends a short "start" pulse on the DATA wire.
- The sensor replies with a stream of 40 bits (humidity, temperature, checksum) by pulling the line HIGH and LOW for different lengths of time.
- The library decodes the pulses and gives you numbers.
- The DATA line needs a **pull-up resistor** (a resistor from DATA to 3.3 V) so it sits HIGH when nobody is talking (`concepts/floating-input`). 3-pin modules include it; a bare 4-pin sensor needs your own 4.7-10 kΩ.
- **Worked example:** the room reads 24 °C and 40 % humidity: you get `24` and `40`.
- Accuracy on a real DHT11 is about ±2 °C and ±5 %.

## Pins and legs
- **VCC**: power, 3V3.
- **DATA**: the single data line, both directions. To a GPIO (the examples use GPIO4, `board.D4`).
- **GND**: ground.
- A bare 4-pin sensor has one unused pin; the 3-pin module has the pull-up built in.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `DATA -> GPIO4`.
- **Step 3:** Bare 4-pin sensor only: `4.7 kΩ from DATA to 3V3`.
- Schematic: `3V3 -> VCC ... DATA -> GPIO4 (4.7 kΩ pull-up to 3V3 if bare) ... GND -> GND`.

## Example code
```python
import board                       # lets us name pins like board.D4
import adafruit_dht                # the DHT library

dht = adafruit_dht.DHT11(board.D4)   # sensor DATA is on GPIO4
print(dht.temperature, "C", dht.humidity, "%")   # print both readings
```
You should see something like `24 C 40 %`.

The older library works too: `Adafruit_DHT.read_retry(Adafruit_DHT.DHT11, 4)` returns `(humidity, temperature)`.

## In Circuitville
- Set **Temperature** (0-50 °C, default 24) and **Humidity** (20-90 %, default 40) in the inspector.
- The **pullup** parameter is `built in` (3-pin module) or `external` (bare sensor, needs your own resistor).
- Values are rounded to whole numbers like the real sensor: `adafruit_dht` returns ints, `Adafruit_DHT` returns floats such as `24.0`.
- Reading it more than about once a second on real hardware gives errors; Circuitville does not enforce that.

## Common mistakes
- **Bare 4-pin sensor with no pull-up.** Reading fails. Fix: add 4.7-10 kΩ from DATA to 3.3 V, or set the pullup to `external` and wire it.
- **Reading too fast on real hardware.** Errors. Fix: wait a second or more between reads.
- **Reversed VCC/GND.** The sensor gets hot or dies. Fix: check the labels.
- **Wrong GPIO in code.** `board.D4` must match the pin you wired.
- **Expecting decimals.** The DHT11 gives whole numbers only. Fix: use the DHT22.

## Safety and real-life notes
- The DHT11 works on 3.3 V or 5 V, but when powered at 5 V its DATA output swings to 5 V: too high for a Pi pin (`concepts/3v3-vs-5v`). Power it from 3V3.
- Readings lag: the sensor takes seconds to follow a change.
- Do not breathe on or wet the sensor.

## Try next
- Drag **Temperature** and see the printout follow.
- Print a warning if humidity is above 70 %.
- Turn an LED on above 30 °C (`components/led`).
- Change the **pullup** to `external` and wire your own resistor.
