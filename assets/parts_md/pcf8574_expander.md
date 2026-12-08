# I/O expander (PCF8574)

**What it is.** A chip that gives you 8 extra pins for the price of two wires. Picture a switchboard operator: the Pi sends one message over the I²C bus ("set pins like this") and the chip flips eight switches for you. You write a **byte** (8 bits, one per pin) to set the pins and read a byte to see them. Every pin is "quasi-bidirectional": writing a 1 only pulls the pin up weakly (about 100 µA), so it works as an input; writing a 0 pulls it down hard, so it can switch an LED or a relay driver.

**What it's for.** The Pi runs out of free pins quickly. Use an expander to add a row of LEDs, a bank of buttons, a keypad, or relay inputs without using more GPIO. It is also the chip hidden inside most I²C LCD backpacks. Read `concepts/i2c` first.

## How it works
- The Pi talks to the chip over **SDA** (data) and **SCL** (clock). Each chip has an **address** so many devices can share the same two wires.
- Each bit of the byte you write matches one pin: bit 0 is P0, bit 7 is P7.
- A **0** bit makes the pin pull to GND firmly. A **1** bit releases the pin with a weak pull-up, so anything else (a button to GND) can pull it low.
- Reading gives the real voltages on the pins: 1 for high, 0 for low.

Worked example: you write `0b11111110`. P0 is pulled low, P1 to P7 are released high. An LED wired from 3.3 V through a 330 Ω resistor to P0 now has current flowing: (3.3 − 2) ÷ 330 ≈ 4 mA, so it lights.

## Pins and legs
- **SDA:** I²C data line. Connect to GPIO2 (pin 3). Data goes both ways.
- **SCL:** I²C clock line. Connect to GPIO3 (pin 5). The Pi drives it.
- **VCC:** power, connect to 3V3.
- **GND:** connect to a Pi GND.
- **INT (optional):** goes low when an input pin changes. Wire it to a GPIO with a pull-up if you want to be told about changes instead of polling.
- **P0 to P7:** the eight pins you control. Each can drive an LED (sink) or read a button.

## Wiring
- **Step 1:** VCC to 3V3 and GND to GND.
- **Step 2:** SDA to GPIO2 and SCL to GPIO3.
- **Step 3:** For an output, wire 3.3 V → 330 Ω → LED anode, LED cathode → P0. The chip sinks current when P0 is 0.
- **Step 4:** For an input, wire a button between P1 and GND. Write a 1 to P1 first.
- **Step 5:** Pick the address (0x20 by default, 0x20-0x27 on a real board by the A0-A2 jumpers). The PCF8574A variant answers at 0x38-0x3F.

```
SDA -> GPIO2   SCL -> GPIO3   VCC -> 3V3   GND -> GND
3V3 -> 330 ohm -> LED anode ... LED cathode -> P0
P1 -> button -> GND
```

## Example code
```python
import smbus2
bus = smbus2.SMBus(1)                   # open I2C bus number 1
ADDR = 0x20                             # the chip's address
bus.write_byte(ADDR, 0b11111110)        # P0 low: an LED wired from 3.3 V to P0 lights up
state = bus.read_byte(ADDR)             # bit n is 1 when pin Pn is high
button_pressed = not (state & 0b00000010)   # button on P1 to GND, written as 1 first
```
You should see the LED on P0 light. When the button on P1 is held, `button_pressed` becomes `True`.

## In Circuitville
- A written 0 sinks with about 50 ohm, a written 1 is a 50 kohm pull-up. A read returns the real pin voltages (above half the supply = 1), so buttons and LEDs on the expander work.
- Active-low LEDs (the other end to 3.3 V through a resistor) are the normal way to show an output: the chip can sink far more than it can source.
- INT is released by reading or writing the chip.
- Set the **address** parameter to match the jumpers. The LCD backpack in `components/lcd1602_i2c` already has its own PCF8574 inside.

## Common mistakes
- **No response:** wrong address (0x20 vs 0x38) or SDA/SCL swapped.
- **LED never lights:** wired to GND instead of 3.3 V. The pin sinks, so wire the LED from 3.3 V.
- **Button always reads 0 or 1:** forgot to write a 1 to that pin first, or no ground connection.
- **No common GND** or no VCC on the chip.
- **5 V on a 3.3 V bus:** use the 3V3 pin for VCC.

## Safety and real-life notes
- Total chip current is limited (about 80 mA across all pins), so use resistors on every LED.
- Real I²C wires need pull-up resistors; Pi boards already have them on GPIO2 and GPIO3.

## Try next
- Light each of the eight LEDs in turn.
- Make a binary counter 0-255 on the LEDs.
- Read two buttons and show them on two LEDs.
- Add a second expander `components/pcf8574a_expander` on a different address.

## Key words
- **Address:** a chip's number on the I²C bus.
- **Byte:** 8 bits, here one per pin.
- **Sink:** pull current into the chip to ground.
