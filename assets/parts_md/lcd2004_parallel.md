# LCD 20x4 (parallel HD44780)

**What it is.** The big sibling of the 16x2: four lines of 20 characters, the same **HD44780** controller (the chip that draws the letters) and the same 16 pins. The controller sees it as two 40-character lines, so the rows start at DDRAM (display memory) addresses `0x00`, `0x40`, `0x14` and `0x54`. Think of a four-line billboard that you update with commands.

**What it's for.**
- Multi-line status screens: sensor values, time, mode and messages together.
- Menus with several options visible at once.
- Practising how real display controllers work.

## How it works
You write to the display with a few control pins and four data pins (4-bit mode):
- **RS** chooses command or character.
- **E** is the "latch now" pulse; the display reads the data on its falling edge.
- **D4-D7** carry each byte as two nibbles (half bytes).

The twist on a 20x4 is the memory layout: the first 40-character line holds rows 1 and 3, the second holds rows 2 and 4. When your code sets the cursor to row 3, the library sends a command for address `0x14`. RPLCD does this for you. Power, contrast and backlight work exactly as on `components/lcd1602_parallel`.

## Pins and legs
- **VSS (GND)**: ground.
- **VDD (5V)**: power; connect to 5 V.
- **V0 (contrast)**: connect to GND for maximum contrast, or to a potentiometer wiper.
- **RS**: register select, input from a GPIO.
- **RW**: connect to GND (write only).
- **E**: enable pulse, input from a GPIO.
- **D0-D3**: leave unwired in 4-bit mode.
- **D4-D7**: data lines from four GPIOs (Pi to screen).
- **A (backlight +)**: connect to 5 V.
- **K (backlight -)**: connect to GND.

## Wiring
- **Step 1:** VSS to GND, VDD to 5 V, RW to GND.
- **Step 2:** V0 to GND, or to a potentiometer wiper for adjustable contrast.
- **Step 3:** RS to GPIO25, E to GPIO24, D4-D7 to GPIO23, 17, 18 and 22.
- **Step 4:** A to 5 V and K to GND.

## Example code
```python
from RPLCD.gpio import CharLCD
import RPi.GPIO as GPIO
# 20 columns, 4 rows; pins_data lists D4, D5, D6, D7 in order
lcd = CharLCD(numbering_mode=GPIO.BCM, cols=20, rows=4, pin_rs=25, pin_e=24, pins_data=[23, 17, 18, 22])
for row in range(4):                        # rows 0, 1, 2, 3
    lcd.cursor_pos = (row, 0)               # go to the start of this row
    lcd.write_string("Row %d" % (row + 1))  # print Row 1, Row 2, ...
```
You should see "Row 1" to "Row 4" stacked on the four lines.

## In Circuitville
Behaves like the [16x2](lcd1602_parallel): the same instruction set, 4/8-bit modes, 8 custom characters and busy-flag/address reads, reported as `line1` ... `line4` (and `lines`). Display shift moves all rows together, with each 40-character line wrapping around. A floating **V0** makes the text unreadable (warning), and the module wants 5 V. The built-in character ROM is the standard A00 table (see the 16x2 page for the simplifications).

## Common mistakes
- **Rows 3 and 4 stay empty.** The library is set to 16 columns, 2 rows. Use `cols=20, rows=4`.
- **No readable text.** V0 is floating. Connect it to GND.
- **Faint text.** 3.3 V power. Use 5 V.
- **Garbage.** The D4-D7 order in `pins_data` is wrong.
- **Nothing at all.** Wrong numbering mode (BCM vs BOARD).

## Safety and real-life notes
- The backlight is bigger than on a 16x2 and draws more current. Use the 5 V pin, never a GPIO.
- Keep RW at GND so the 5 V screen can never drive your 3.3 V pins.

## Try next
- Show a different message on each line.
- Make a "Loading..." bar by writing block characters one by one.
- Define a custom character and print it on row 4.
- Write a function that prints a long string and breaks it across rows 1-4 yourself.
