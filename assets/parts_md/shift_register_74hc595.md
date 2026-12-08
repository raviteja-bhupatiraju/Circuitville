# 74HC595 shift register

**What it is.** A chip that turns **3 GPIO pins into 8 outputs**. Imagine a row of eight light switches, and a helper who flips them for you: you whisper the pattern to the helper one switch at a time, then say "now!" and all eight change together. You send 8 bits one at a time (DS data + SHCP clock), then pulse STCP to show them all at once. See `concepts/shift-register`.

**What it's for.** Running 8 LEDs (a chase light or a binary counter), driving a 7-segment display (`components/seven_seg`) or an LED bar (`components/led_bar`) when you are running out of GPIO pins. You can chain several chips for 16, 24 ... outputs.

## How it works
The chip has two stages:
- **The shift register** (8 little memory cells in a row). Each time the clock pin (SHCP) goes from low to high, every bit moves one cell along, and the bit on DS (data) enters at the start.
- **The latch** (a second set of 8 cells connected to the pins Q0-Q7). Only when STCP goes from low to high does the latch copy the shift register. This is why the LEDs don't flicker while you are still sending bits.

To send the byte `00000100` (that is 4): put each bit on DS, one at a time, pulsing SHCP after each. After 8 bits, pulse STCP and Q2 lights (bit 2 is the third from the right, counting from 0).

## Pins and legs
- **DS (data)**: the bit you are sending. Input, from a GPIO.
- **SHCP (shift clock)**: pulse it to push the bit on DS in. Input, from a GPIO.
- **STCP (latch)**: pulse it to show the 8 bits on the outputs. Input, from a GPIO.
- **OE (tie to GND)**: output enable. Low means outputs are on. Connect to GND.
- **MR (tie to 3V3)**: master reset, active low. Hold it high or the chip keeps clearing itself. Connect to 3V3.
- **VCC**: power, to 3V3. **GND**: to GND.
- **Q0 ... Q7**: the eight outputs. Each can drive a small LED with a resistor.

## Wiring
- **Step 1:** VCC to 3V3, GND to GND.
- **Step 2:** OE to GND and MR to 3V3. Never leave them floating (see `concepts/floating-input`).
- **Step 3:** DS, SHCP, STCP to three GPIOs (for example 17, 27, 22).
- **Step 4:** Each Q output through a resistor (330 ohm) to an LED anode, LED cathode to GND. The resistor limits the current; see `concepts/current-limiting`.

`Qn -> 330 ohm -> LED anode ... cathode -> GND`

## Example code
```python
import RPi.GPIO as GPIO
import time

DATA, CLOCK, LATCH = 17, 27, 22       # DS, SHCP, STCP

GPIO.setmode(GPIO.BCM)                 # use GPIO numbers
for pin in (DATA, CLOCK, LATCH):
    GPIO.setup(pin, GPIO.OUT, initial=0)   # all three are outputs, start low

def shift_out(byte):
    """Send 8 bits (most significant first), then latch them to the outputs."""
    for i in range(7, -1, -1):
        GPIO.output(DATA, (byte >> i) & 1)    # put the bit on the data line
        GPIO.output(CLOCK, 1)                 # rising edge: the chip takes the bit in
        GPIO.output(CLOCK, 0)
    GPIO.output(LATCH, 1)                     # rising edge: show the 8 bits on Q0..Q7
    GPIO.output(LATCH, 0)

try:
    while True:
        for i in range(8):
            shift_out(1 << i)                 # one LED on: 1, 2, 4, 8 ...
            time.sleep(0.1)
finally:
    GPIO.cleanup()
```
You should see a single lit LED run along the row.

## In Circuitville
The chip behaves as described: bits enter on each SHCP rising edge and appear on Q0-Q7 only on the STCP rising edge. OE and MR must be wired.

## Common mistakes
- **Nothing lights.** OE is floating or MR is not tied high. Tie OE to GND and MR to 3V3.
- **Nothing changes until later.** You forgot the final STCP latch pulse.
- **Pattern is mirrored.** You sent bits in the opposite order. Swap the `range(7, -1, -1)` direction.
- **LEDs very dim or very bright.** No resistor, or too big a one.
- **No power or ground.** Check VCC and GND.

## Safety and real-life notes
The datasheet allows about 35 mA per output and 70 mA for the whole chip, so keep each LED to roughly 10 mA. For bigger loads, put a transistor or `components/uln2003_array` after the output.

## Try next
- Make the light run back and forth (a "Cylon" scanner).
- Count in binary from 0 to 255 on the eight LEDs.
- Show the digits 0-9 on a 7-segment display with only 3 pins.
- Chain a second chip: send 16 bits instead of 8.

## Key words
- **Bit**: a single 0 or 1.
- **Clock**: a pulse that tells a chip "take the next bit now".
- **Latch**: a memory that holds a value until told to update.
