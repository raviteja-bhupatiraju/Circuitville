# EEPROM memory (AT24C32)

**What it is.** A tiny notebook for your project. **EEPROM** is memory that remembers what you wrote **even with the power off**, unlike the Pi's normal memory (RAM), which forgets everything when it is unplugged. The AT24C32 holds 4 KB (4096 bytes). You give it a 16-bit **address** (which page of the notebook, which line) and then read or write bytes. This is the chip on the back of most DS3231 clock modules (at address 0x57).

**What it's for.** Saving settings, high scores, calibration numbers, or a small log that must survive a power cut.

## How it works
- The chip sits on the I2C bus (`concepts/i2c`) with its own device address, `0x50` by default (`0x50`-`0x57` using the A0-A2 pins).
- To **write**: send the device address, then the two address bytes (high, low), then the data bytes.
- To **read**: first send the two address bytes (this sets the chip's "pointer"), then read the number of bytes you want. It moves the pointer along for you.
- Memory is divided into **pages** of 32 bytes. **Worked example:** if you write 4 bytes starting at byte 30 of a page, only 2 fit before the page end; the other 2 wrap round to the start of the *same* page and overwrite bytes you stored earlier. Start page writes at a page boundary or write in small chunks.
- An erased byte reads `0xFF`.

## Pins and legs
- **SDA**: I2C data. To GPIO2.
- **SCL**: I2C clock. To GPIO3.
- **VCC**: power. To 3V3.
- **GND**: ground.
- **WP** (write protect): leave unconnected or tie to GND to allow writes. Tied HIGH, the chip becomes read-only.

## Wiring
- **Step 1:** `3V3 -> VCC`, `GND -> GND`.
- **Step 2:** `GPIO2 -> SDA`, `GPIO3 -> SCL`. (The Pi already has the I2C pull-ups.)
- **Step 3:** `WP -> GND` (or leave open).
- Schematic: `GPIO2 -> SDA, GPIO3 -> SCL, 3V3 -> VCC, GND -> GND, WP -> GND`.

## Example code
```python
import smbus2
bus = smbus2.SMBus(1)                                      # I2C bus 1 = GPIO2/GPIO3
ADDR = 0x50                                                # chip address
bus.write_i2c_block_data(ADDR, 0x00, [0x10, 72, 105])      # address 0x0010, then the bytes "Hi"
msgs = [smbus2.i2c_msg.write(ADDR, [0x00, 0x10]),          # set the pointer to address 0x0010
        smbus2.i2c_msg.read(ADDR, 2)]                      # then read 2 bytes
bus.i2c_rdwr(*msgs)
print(list(msgs[1]))                                       # prints [72, 105]
```
You should see `[72, 105]`, the numbers for "H" and "i".

## In Circuitville
- 4096 bytes, erased value 0xFF, 32-byte pages: a write that crosses a page boundary wraps to the start of the same page (a classic surprise). Reads continue sequentially across pages.
- The contents are kept in the simulation and survive between program runs, just like the real chip survives power cycles.
- Writes finish instantly (ACK polling always succeeds). A write attempted while WP is high is ignored and Circuitville tells you.
- The **address** parameter (default 0x50 = 80) sets the I2C address. The EEPROM on a DS3231 module answers at 0x57.

## Common mistakes
- **Writing without the two address bytes.** Data lands in the wrong place. Fix: always send high byte then low byte first.
- **Writing across a page boundary.** Old bytes get overwritten. Fix: keep each write inside one 32-byte page.
- **WP tied HIGH.** Writes are ignored. Fix: tie WP to GND.
- **Wrong address.** Nothing answers. Fix: check the A0-A2 wiring and the **address** parameter (or 0x57 on a DS3231 module).
- **Reading back immediately on real hardware.** The chip needs a few ms to finish a write; Circuitville finishes instantly.

## Safety and real-life notes
- Real EEPROM wears out after about a million writes per byte; do not write in a fast loop.
- A write takes about 5 ms on a real chip.
- Power cuts mid-write can corrupt that page.

## Try next
- Write your name and read it back.
- Stop the program, run it again and read without writing: the data is still there.
- Tie WP high and see that writes are ignored.
- Cross a page boundary on purpose and watch the wrap-around.
