# Temperature + humidity sensor (DHT22)

**What it is.** A digital sensor that reports **temperature** and **humidity** (how much water vapour is in the air) on a single data wire. It is the white DHT22 (also sold as AM2302), a better version of the blue DHT11 (`components/dht11_sensor`): it measures −40 to 80 °C and 0-100 % humidity, with decimals.

**What it's for.** Room or greenhouse monitors, weather stations, a "too humid" fan switch, comparing indoor and outdoor air.

## How it works
- Your Pi sends a short "start" pulse on DATA. The sensor answers with 40 bits (humidity, temperature, checksum) as a pattern of short and long HIGH pulses.
- The library decodes them into numbers like `23.4` °C and `41.5` %.
- The DATA line needs a **pull-up resistor** (from DATA to 3.3 V) so it sits HIGH when idle (`concepts/floating-input`).
- **Worked example:** a bare 4-pin sensor, DATA to GPIO4, with a 4.7 kΩ resistor to 3V3. Idle: the pull-up holds 3.3 V. During a read the sensor pulls the line low in short pulses.
- Accuracy on a real DHT22 is about ±0.5 °C and ±2-5 % humidity.

## Pins and legs
- **VCC**: power, 3V3 (or 5 V).
- **DATA**: the single data wire. To a GPIO (the examples use GPIO4).
- **GND**: ground.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `DATA -> GPIO4`.
- **Step 3:** Bare 4-pin sensor: a 4.7-10 kΩ resistor from DATA to 3.3 V. 3-pin modules have it built in (set the **pullup** parameter).
- Schematic: `3V3 -> VCC ... DATA -> GPIO4 (pull-up to 3V3) ... GND -> GND`.

## Example code
```python
import board, adafruit_dht              # pin names and the DHT library
dht = adafruit_dht.DHT22(board.D4)      # sensor DATA on GPIO4
print(dht.temperature, dht.humidity)    # temperature in C, humidity in %
```
You should see two numbers, like `24.0 40.0`.

The older `Adafruit_DHT.read_retry(Adafruit_DHT.DHT22, 4)` also works.

## In Circuitville
- Set **Temperature** (-40 to 80 °C, default 24) and **Humidity** (0-100 %, default 40) in the inspector.
- The **pullup** parameter is `built in` or `external`: a bare 4-pin DHT22 needs your own 4.7-10 kΩ from DATA to 3.3 V.

## Common mistakes
- **Reading it more than once every 2 seconds on real hardware.** It can't keep up. Fix: wait 2 s between reads.
- **Missing pull-up on a bare sensor.** Reads fail. Fix: add 4.7-10 kΩ from DATA to 3.3 V.
- **Wrong GPIO in code.** Fix: `board.D4` must match the wire.
- **Powered from 5 V with DATA straight to a Pi pin.** The line can reach 5 V and damage the pin. Fix: use 3V3 (`concepts/3v3-vs-5v`).
- **Reversed power pins.** The sensor burns out. Fix: check VCC and GND.

## Safety and real-life notes
- Do not wet the sensor; condensation gives wrong readings.
- Allow time: it responds slowly to quick changes.
- Real reads occasionally fail with a checksum error; just try again.

## Try next
- Drag **Temperature** and **Humidity** and watch the printout.
- Print "Too humid!" above 70 %.
- Compare with `components/dht11_sensor`.
- Show the values on an LCD (`components/lcd1602_i2c`).
