# I/O expander (PCF8574A)

**What it is.** The twin of the PCF8574 (`components/pcf8574_expander`): the same 8 quasi-bidirectional pins over I²C, but it answers at addresses 0x38-0x3F so both chips can share a bus. Think of two switchboards with different phone numbers on the same line. "Quasi-bidirectional" means a 1 only releases the pin (a weak pull-up) while a 0 pulls it down hard.

**What it's for.** More pins for LEDs, buttons, relay inputs or a keypad when the Pi has run out. Using the A variant lets you add a second expander next to an LCD backpack or another PCF8574 without an address clash. See `concepts/i2c`.

## How it works
- The Pi sends one byte over SDA/SCL; each bit sets one pin (bit 0 = P0, bit 7 = P7).
- Writing **0** pulls the pin to GND firmly. Writing **1** releases it weakly high, so it can be an input.
- Reading returns the real pin voltages, one bit per pin.

Worked example: `0b01111111` is bit 7 = 0, the rest 1. Only P7 is pulled low. An LED from 3.3 V through 330 Ω to P7 sees about (3.3 − 2) ÷ 330 ≈ 4 mA and lights. The chip can sink much more current than it can source, so LEDs go from 3.3 V to the pin.

## Pins and legs
- **SDA:** data line, to GPIO2 (pin 3).
- **SCL:** clock line, to GPIO3 (pin 5).
- **VCC:** to 3V3.
- **GND:** to a Pi GND.
- **INT (optional):** goes low when an input changes. Connect to a GPIO with a pull-up for change alerts.
- **P0 to P7:** the eight pins. Connect LEDs (other end to 3.3 V through a resistor) or buttons (other end to GND).

## Wiring
- **Step 1:** VCC to 3V3, GND to GND.
- **Step 2:** SDA to GPIO2, SCL to GPIO3.
- **Step 3:** LEDs: 3.3 V → 330 Ω → LED anode, cathode → a P pin.
- **Step 4:** Buttons: P pin → button → GND, and write a 1 to that pin.
- **Step 5:** The A0-A2 jumpers pick the address within 0x38-0x3F.

```
SDA -> GPIO2   SCL -> GPIO3   VCC -> 3V3   GND -> GND
3V3 -> 330 ohm -> LED anode ... LED cathode -> P7
```

## Example code
```python
import smbus2
bus = smbus2.SMBus(1)                 # open I2C bus number 1
ADDR = 0x38                           # PCF8574A default address
bus.write_byte(ADDR, 0b01111111)      # P7 low, everything else released (high)
print(bin(bus.read_byte(ADDR)))       # the real state of all 8 pins
```
You should see the LED on P7 light, and the printed value showing the pin states.

## In Circuitville
Identical to the PCF8574 (see that page): a 0 sinks hard (about 50 ohm), a 1 is a weak pull-up, reads return the real pin voltages. Only the default address (0x38) differs; change the **address** parameter to move it within 0x38-0x3F.

## Common mistakes
- **"Device not found":** you used 0x20 (that is the plain PCF8574). This part is 0x38.
- **Address clash:** two devices on the same address; change the jumpers or the **address** parameter.
- **LED on the wrong side:** the pin sinks current, wire the LED from 3.3 V.
- **Input stuck:** forgot to write 1 to that pin before reading a button.
- **SDA and SCL swapped, or no power.**

## Safety and real-life notes
- Keep to 3.3 V on VCC when talking to the Pi.
- Total current across the pins is limited, so always use resistors on LEDs.

## Try next
- Sweep a single lit LED across P0-P7 and back.
- Show a button state on an LED on another pin.
- Combine it with a PCF8574 on 0x20 and use both.

## Key words
- **I²C:** a two-wire bus for talking to chips.
- **Quasi-bidirectional:** each pin works as input or output without a direction setting.
