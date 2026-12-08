# EEPROM memory (AT24C256)

**What it is.** A tiny notebook that remembers what you write **even with the power off**. **EEPROM** is memory that survives unplugging, unlike the Pi's normal RAM. The AT24C256 holds 32 KB (32768 bytes). It uses the same protocol as the AT24C32 (a 16-bit address) but is eight times bigger, with 64-byte pages.

**What it's for.** Saving settings, high scores, calibration, small data logs, or a lookup table (like fonts or sound samples) that must survive power cuts.

## How it works
- The chip sits on the I2C bus (`concepts/i2c`) with its own device address.
- To **write**: send the device address, two address bytes (high, low), then the data.
- To **read**: send the two address bytes (this moves the chip's pointer), then read as many bytes as you like.
- Memory is divided into **pages** of 64 bytes. **Worked example:** writing 3 bytes at address 0x7FF0 (in the last page) is fine; a write that starts near the end of a page wraps back to the *start of the same page*, overwriting data.
- The 16-bit address needs two bytes. The highest address is 0x7FFF (32767).
- An erased byte reads `0xFF`.

## Pins and legs
- **SDA**: I2C data. To GPIO2.
- **SCL**: I2C clock. To GPIO3.
- **VCC**: power. To 3V3.
- **GND**: ground.
- **WP** (write protect): leave unconnected or tie to GND to allow writes. Tied HIGH, the chip is read-only.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `GPIO2 -> SDA`, `GPIO3 -> SCL`.
- **Step 3:** `WP -> GND` (or leave open).
- Default address 0x50 (0x50-0x53 on a real chip with A0-A1; the **address** parameter is shown as 0x50-0x57 by A0-A2).
- Schematic: `GPIO2 -> SDA, GPIO3 -> SCL, 3V3 -> VCC, GND -> GND, WP -> GND`.

## Example code
```python
import smbus2
bus = smbus2.SMBus(1)                                        # I2C bus 1 = GPIO2/GPIO3
ADDR = 0x50                                                  # chip address
bus.write_i2c_block_data(ADDR, 0x7F, [0xF0, 1, 2, 3])        # address 0x7FF0, then the bytes 1, 2, 3
msgs = [smbus2.i2c_msg.write(ADDR, [0x7F, 0xF0]),            # set the pointer to 0x7FF0
        smbus2.i2c_msg.read(ADDR, 3)]                        # then read 3 bytes
bus.i2c_rdwr(*msgs)
print(list(msgs[1]))                                         # prints [1, 2, 3]
```
You should see `[1, 2, 3]`.

## In Circuitville
- Behaves like the AT24C32 (see `components/at24c32_eeprom`) with 32768 bytes and 64-byte pages: a page write that runs past the end of a page wraps inside that page.
- Contents persist between runs, erased bytes read 0xFF, writes are instant.
- A write attempted while WP is high is ignored.
- The **address** parameter (default 0x50 = 80) sets the I2C address.

## Common mistakes
- **Using a one-byte address.** Both address bytes are required. Fix: send high byte then low byte.
- **Writing across a 64-byte page boundary.** Data wraps and overwrites. Fix: split writes at page ends.
- **WP tied HIGH.** Writes are ignored. Fix: tie to GND.
- **Wrong address.** No answer. Fix: match the wiring and the **address** parameter.
- **Mixing up with the AT24C32.** Page size differs (64 vs 32 bytes).

## Safety and real-life notes
- Real EEPROM cells wear out after about a million writes; avoid writing the same byte in a fast loop.
- Each write takes a few ms on a real chip; wait or poll before the next.
- Power loss mid-write can corrupt that page.

## Try next
- Store a number and read it back after restarting the program.
- Write 100 bytes in 64-byte chunks.
- Tie WP high and see the write refused.
- Save a score and keep the best one across runs.
