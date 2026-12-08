# ADXL345 accelerometer

**What it is.** A tiny chip that feels **acceleration** (changes in speed) in three directions: **X, Y and Z**. Even when still, it feels gravity pulling down. Picture a ball resting in a box: tilt the box and the ball presses against a different wall. The chip measures that push on each axis, so it tells you how the board is **tilted**. Device ID `0xE5`. Values are in **g** (1 g = normal gravity, 9.8 m/s²).

**What it's for.** Tilt meters and digital levels, game controllers, step counters, "board was dropped" detectors.

## How it works
- Flat on a table, Z reads about +1 g and X and Y read about 0.
- Tilt the board and gravity spreads across the axes. Tilt 30° around Y and X reads about 0.5 g (sin 30° = 0.5).
- The chip sends each axis as a 16-bit signed number (it can be negative), low byte first ("little-endian").
- At full resolution, **256 counts = 1 g**. **Worked example:** a reading of 128 on X means 0.5 g, so the board is tilted about 30°.
- It sleeps at power-up. You must switch on measuring before reading.

## Pins and legs
- **SDA**: I2C data. To GPIO2.
- **SCL**: I2C clock. To GPIO3.
- **VCC**: power. The GY-291 board has a regulator and takes 3.3 V or 5 V; use 3V3.
- **GND**: ground.
- The **SDO / ALT ADDRESS** pin picks the address: low = `0x53` (default), high = `0x1D`.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `GPIO2 -> SDA`, `GPIO3 -> SCL` (`concepts/i2c`).
- **Step 3:** Leave SDO low for `0x53`; set the **address** parameter if you change it.
- Schematic: `GPIO2 -> SDA, GPIO3 -> SCL, 3V3 -> VCC, GND -> GND`.

## Example code
```python
import board, adafruit_adxl34x          # libraries for the board and the chip
i2c = board.I2C()                       # open the I2C bus
accel = adafruit_adxl34x.ADXL345(i2c)   # connect to the chip
print(accel.acceleration)               # (x, y, z) in m/s^2
```
Flat on the desk you should see Z near 9.8 and X, Y near 0.

Plain smbus2: write `0x08` to register `0x2D` (measure), then read 6 bytes from `0x32` as three little-endian signed 16-bit numbers.

## In Circuitville
- Set **Tilt X** and **Tilt Y** (-90° to 90°, like the MPU6050).
- The chip starts in standby and reports zero until POWER_CTL (`0x2D`) bit 3 is set.
- DATA_FORMAT (`0x31`) selects the range and full-resolution / left-justify modes: 256 LSB/g (3.9 mg/LSB) in full resolution or at ±2 g, 128 / 64 / 32 LSB/g at ±4 / 8 / 16 g otherwise.
- The offset registers `0x1E..0x20` (15.6 mg/LSB) are applied.
- The FIFO, tap, activity and interrupt features are not simulated (INT_SOURCE just shows DATA_READY).

## Common mistakes
- **Reading data while the chip is still in standby.** You get zeros. Write `0x08` to `0x2D` first.
- **Forgetting the signed little-endian decode.** Tilts look like huge numbers. Combine low and high bytes, then treat the result as signed.
- **Mixing up `0x53` and `0x1D`.** No answer. Match the SDO wiring and the **address** parameter.
- **Wrong voltage on a bare chip.** The bare ADXL345 is a 3.3 V part.
- **Swapped SDA/SCL.** Nothing is found on the bus.

## Safety and real-life notes
- Real accelerometers are noisy and have small offsets; calibrate by reading while level.
- They feel movement too: shaking the board looks like tilt. Average several readings.

## Try next
- Drag **Tilt X** and watch the X value change.
- Turn an LED on when tilt passes 15° (see the MPU6050 tilt idea in `components/mpu6050`).
- Change DATA_FORMAT to ±16 g and see how counts per g change.
- Build a digital level that shows "flat" when X and Y are near 0.

## Key words
- **Acceleration**: how fast speed changes; gravity counts as one.
- **g**: the unit equal to Earth's gravity.
- **LSB**: the smallest step the chip reports.
