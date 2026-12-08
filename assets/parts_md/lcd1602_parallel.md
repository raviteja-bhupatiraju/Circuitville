# LCD 16x2 (parallel HD44780)

**What it is.** The classic two-line, 16-character text display with a Hitachi **HD44780** controller (the small chip that knows how to draw letters). It is like a mini notice board that you write on with commands. It needs many wires: 4 or 8 data pins, RS, E, power, contrast (V0) and backlight. Cheap and fully driven by GPIO bit-banging (your program wiggles the pins itself), so any library works (RPLCD, Adafruit_CharLCD, hand-written scripts).

**What it's for.**
- Showing sensor readings, clocks, menus or messages without a computer screen.
- Learning how a real display chip is controlled, one command at a time.
- Projects where the I2C pins are busy (`components/lcd1602_i2c` is the 4-wire version).

## How it works
The screen has two lines of 16 boxes, each a grid of 5x8 dots. The controller keeps the characters in memory (**DDRAM**) and draws them. You talk to it with a few pins:
- **RS** says whether the byte is a command (0) or a character (1).
- **E** (enable) is a short pulse. On its falling edge (HIGH to LOW) the screen reads the data pins.
- **D4-D7** carry the data. In **4-bit mode** each byte goes in two halves of 4 bits, so only four data wires are needed.

To print "A": set RS = 1, put the upper 4 bits on D4-D7, pulse E, then put the lower 4 bits and pulse E again. The library does this for you.

**Contrast** comes from the voltage on V0. Near GND gives dark, clear characters; too high and the text fades out.

## Pins and legs
- **VSS (GND)**: ground. Connect to GND.
- **VDD (5V)**: power. Connect to 5 V.
- **V0 (contrast)**: connect to GND for maximum contrast, or to the middle pin of a 10 kΩ potentiometer between 5 V and GND to adjust it.
- **RS**: register select. Input; connect to a GPIO.
- **RW**: read/write. Connect to GND (write only).
- **E**: enable pulse. Input; connect to a GPIO.
- **D0-D3**: the lower four data lines. Leave unwired in 4-bit mode.
- **D4-D7**: the upper four data lines. Connect to four GPIOs; data flows from the Pi to the screen.
- **A (backlight +)**: connect to 5 V (through the board's resistor).
- **K (backlight -)**: connect to GND.

## Wiring
- **Step 1:** VSS to GND, VDD to 5 V, RW to GND.
- **Step 2:** V0 to GND (or a potentiometer wiper) so the text is readable.
- **Step 3:** RS to GPIO25, E to GPIO24, D4 to GPIO23, D5 to GPIO17, D6 to GPIO18, D7 to GPIO22.
- **Step 4:** A to 5 V and K to GND. In 8-bit mode wire `D0`-`D7` too.

## Example code
```python
from RPLCD.gpio import CharLCD
import RPi.GPIO as GPIO
# BCM numbering = GPIO numbers; pins_data lists D4, D5, D6, D7 in order
lcd = CharLCD(numbering_mode=GPIO.BCM, cols=16, rows=2, pin_rs=25, pin_e=24, pins_data=[23, 17, 18, 22])
lcd.write_string("Hello, Circuitville!")   # text on line 1
lcd.cursor_pos = (1, 0)             # move to row 1 (second line), column 0
lcd.write_string("Line two")        # text on line 2
```
You should see "Hello, Circuitville!" on the top line and "Line two" below it.

## In Circuitville
The part decodes the real bus on the falling edge of E: clear, home, entry mode (direction and display shift), display on/off with cursor and blink, cursor/display shift, function set (4/8-bit, 1/2 lines; the reset sequence `0x33`, `0x32` works), CGRAM (8 custom 5x8 characters) and DDRAM addressing (line 2 starts at `0x40`). If the program reads (RW=1) the busy flag is always 0 and the address counter/data come back as on the real chip. The text is shown on the canvas and reported as `line1`, `line2` (a custom character appears as U+E000-U+E007, shown `▒` on the canvas; `°` is code `0xDF`).

**V0 / power.** V0 wired to anything (GND, a potentiometer wiper) is fine; a **floating V0 gives no readable text** and a warning. Power from 5 V: at 3.3 V a warning explains that the text is usually too faint.

Simplified: the built-in character ROM is the standard A00 table for ASCII (so `\` shows as a yen sign and `~`/DEL as arrows, exactly like the real part); Japanese and other special characters show as blanks; timing (execution time) is not modelled.

## Common mistakes
- **Blank screen or only boxes.** No contrast wire: V0 is floating. Connect it to GND.
- **Text too faint.** The module is powered from 3.3 V. Use 5 V.
- **Garbage characters.** Swapped data pins, or the initialisation sequence was skipped.
- **Nothing happens.** The pin numbers are in the wrong numbering mode (BCM vs BOARD).
- **Backlight lit but no text.** The backlight is separate; re-check RS, E and D4-D7.

## Safety and real-life notes
- Keep RW at GND. If you ever read from a 5 V screen, its outputs could push 5 V into a 3.3 V Pi pin.
- The backlight draws tens of milliamps; always feed it from the 5 V pin, never from a GPIO.
- Contrast needs fine tuning on real hardware; a potentiometer is worth adding.

## Try next
- Write your name in the middle of line 2 using `cursor_pos`.
- Show a counter that updates once a second.
- Make a custom character (a heart) in CGRAM and print it.
- Switch to 8-bit mode by also wiring D0-D3.

## Key words
- **HD44780**: the controller chip in almost every character LCD.
- **DDRAM**: display memory holding the characters shown.
- **Contrast**: how dark the characters look against the background.
- **Nibble**: 4 bits, half a byte.
