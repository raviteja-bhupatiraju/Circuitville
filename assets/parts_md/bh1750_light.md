# BH1750 light sensor

**What it is.** A digital light meter on a tiny board. It measures how bright it is and reports the answer in **lux** (the unit for brightness as people see it): about 300 lx in a bright room, 100,000 lx in full sun. It is like the light meter in a camera. Unlike a simple LDR (`components/ldr`), it needs no ADC: it speaks I2C (`concepts/i2c`) and sends a number. It talks in commands, not registers: write a one-byte command, then read two bytes.

**What it's for.** Automatic night lights, screen brightness, plant-light monitors, "is the curtain open?" alarms, weather stations.

## How it works
- You send a command such as "start measuring continuously" (`0x10`).
- The chip measures for about 120-180 ms on real hardware.
- You read two bytes: a 16-bit raw number.
- The real lux is that number divided by **1.2**. **Worked example:** raw = 360 → 360 ÷ 1.2 = **300 lux**.
- The 16-bit range tops out at 65535 raw (about 54,612 lux at this setting).

## Pins and legs
- **SDA**: I2C data. To GPIO2.
- **SCL**: I2C clock. To GPIO3.
- **VCC**: power. The GY-302 board has a regulator and takes 3.3 V or 5 V; use 3V3.
- **GND**: ground.
- The **ADDR** pin picks the address: low or open = `0x23` (default), high = `0x5C`. Set the **address** parameter to match.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `GPIO2 -> SDA`, `GPIO3 -> SCL`.
- **Step 3:** Leave ADDR unconnected for `0x23`.
- Schematic: `GPIO2 -> SDA, GPIO3 -> SCL, 3V3 -> VCC, GND -> GND`.

## Example code
```python
import smbus2, time
bus = smbus2.SMBus(1)                            # I2C bus 1 = GPIO2/GPIO3
bus.write_byte(0x23, 0x01)                       # power on
bus.write_byte(0x23, 0x10)                       # continuous, 1 lx resolution
time.sleep(0.18)                                 # wait for the first measurement
hi, lo = bus.read_i2c_block_data(0x23, 0x10, 2)  # read two bytes
print((hi << 8 | lo) / 1.2, "lux")               # join the bytes, divide by 1.2
```
With the default 300 lux you should see about 300.0 lux.

With CircuitPython: `import adafruit_bh1750; sensor = adafruit_bh1750.BH1750(i2c); print(sensor.lux)`.

## In Circuitville
- Set **Light level** (lux), 0 to 65535, default 300.
- Commands: `0x00` power down, `0x01` power on, `0x07` reset, `0x10` / `0x11` / `0x13` continuous high-resolution / high-resolution 2 / low-resolution, `0x20` / `0x21` / `0x23` the one-time versions (the chip powers down afterwards; the result stays readable), `0x40..0x7F` the measurement-time register.
- The two result bytes are lux x 1.2 (x2 in high-resolution mode 2, scaled by MTreg / 69), saturating at 65535.
- Measurements are instant (no 120-180 ms wait is needed).

## Common mistakes
- **Forgetting the divide by 1.2.** Your lux is 20 % too high. Fix: divide the raw value by 1.2.
- **Reading before sending a measurement command.** You get 0. Fix: send `0x10` (or `0x20`) first.
- **Wrong address.** No answer. Fix: ADDR low = `0x23`, high = `0x5C`, and match the parameter.
- **Not joining the bytes properly.** Values jump. Fix: `(hi << 8) | lo`.
- **Powering a bare chip from 5 V.** The bare BH1750 is 3.3 V; only the GY-302 board is safe on 5 V.

## Safety and real-life notes
- Real sensors see through a small window: don't cover it with a finger shadow.
- Artificial lights flicker at 100/120 Hz; averaging helps.
- Direct sun can exceed the sensor's top range.

## Try next
- Set **Light level** to 0, 100, 1000 and watch the printout.
- Turn an LED on when the room is dark (below 50 lux) (`components/led`).
- Try the one-time mode `0x20`.
- Change the address to `0x5C` and fix the program to match.
