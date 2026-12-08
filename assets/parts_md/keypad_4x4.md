# Keypad 4×4

**What it is.** 16 push buttons laid out as a grid, like a phone keypad with extra letters. Instead of 16 wires, it uses only 8: 4 **row** wires and 4 **column** wires. Pressing a key connects its row to its column. Think of a city street map: any corner is found by one street going across and one going down.

**What it's for.** A door code, a calculator, a safe, a menu for a project, or a password lock.

## How it works
- Each key sits where a row wire crosses a column wire.
- Nothing is connected until a key is pressed. Pressing makes a tiny bridge between that row and column.
- To find the pressed key you **scan**: make the columns inputs (with a pull-down), then set one row HIGH at a time. If a column reads HIGH, the key at (that row, that column) is down.
- The pull-down resistor makes an idle column read LOW instead of floating (`concepts/floating-input`).

Example: you press key "5". That key is at row 2, column 2. When your program sets row 2 HIGH, column 2 reads HIGH, so you know it is "5". See `concepts/keypad`.

## Pins and legs
- **Row 1, Row 2, Row 3, Row 4** (passive): connect to four GPIOs set as outputs.
- **Col 1, Col 2, Col 3, Col 4** (passive): connect to four GPIOs set as inputs with pull-downs.
- Layout of keys: row 1 is `1 2 3 A`, row 2 is `4 5 6 B`, row 3 is `7 8 9 C`, row 4 is `* 0 # D`.

## Wiring
- **Step 1:** `Row 1 -> GPIO5`, `Row 2 -> GPIO6`, `Row 3 -> GPIO13`, `Row 4 -> GPIO19`.
- **Step 2:** `Col 1 -> GPIO12`, `Col 2 -> GPIO16`, `Col 3 -> GPIO20`, `Col 4 -> GPIO21`.
- **Step 3:** The code turns on the Pi's built-in pull-downs for the columns, so no extra resistors are needed. On a breadboard without that, add 10 k from each column to GND.

```
rows -> GPIO5,6,13,19 (outputs)     cols -> GPIO12,16,20,21 (inputs, pull-down)
```

## Example code
```python
from gpiozero import OutputDevice, DigitalInputDevice
from time import sleep
rows = [OutputDevice(p) for p in (5, 6, 13, 19)]                  # one output per row
cols = [DigitalInputDevice(p, pull_up=False) for p in (12, 16, 20, 21)]   # inputs with pull-down
KEYS = ["123A", "456B", "789C", "*0#D"]                            # the key labels
for r, row in enumerate(rows):
    row.on()                      # send current down this row
    sleep(0.05)                   # give the signal time to settle
    for c, col in enumerate(cols):
        if col.value: print(KEYS[r][c])   # this column is HIGH: that key is down
    row.off()                     # turn the row off before the next one
```
Hold a key in Circuitville and run it; the printed character is that key.

## In Circuitville
Select the keypad and press-and-hold keys in the inspector.

## Common mistakes
- **Columns without a pull-down.** They float and give random "presses".
- **Leaving a row HIGH** while scanning the next one. Always turn the row off.
- **No `sleep` after setting a row.** The signal needs a moment to settle.
- **Rows and columns swapped.** Letters come out in the wrong places.
- **Holding several keys** at once can give ghost keys.

## Safety and real-life notes
Real keypads are a membrane or contact grid and can wear out. Real switches also bounce, so ignore repeated reads of the same key (`concepts/debouncing`).

## Try next
- Print a key only when it changes (see the `last` idea in a loop).
- Collect four keys into a code.
- Unlock an LED when the code is `1234`.
- Beep a buzzer on every key.
