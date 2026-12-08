# NeoPixel matrix

**What it is.** A grid of **WS2812** RGB LEDs (8x8 by default) on one data wire, like a tiny TV screen with 64 big pixels. Each pixel has its own small chip, so each one can be any colour. Pixels run left to right, row by row. Set **rows** and **cols** in the inspector (max 16x16).

**What it's for.**
- Scrolling text and simple pictures.
- Pixel art, animations and tiny games.
- A mood lamp or a colourful clock face.

## How it works
The Pi sends a stream of colour numbers down one wire (**DIN**): 3 bytes per pixel (green, red, blue). The first pixel keeps its 3 bytes and passes everything else through **DOUT** to the next pixel, and so on along the grid. Then all the pixels light up at once when you call `show()`. See `concepts/neopixel`.

Position to index: pixel number = row × cols + col. On an 8x8 grid, row 1 column 1 is 1 × 8 + 1 = **9**. That is why the example sets `m[9]`.

Power is the big thing here: each pixel can draw about 60 mA at full white. A full-white 64-pixel matrix draws 64 × 60 mA ≈ **3.8 A**. That is far more than the Pi can give, so use a proper 5 V supply. At low brightness the demand drops a lot (30 % brightness is about a third).

## Pins and legs
- **5V**: power in. Connect to a 5 V supply (a proper one for a big matrix).
- **DIN (data)**: data in. Connect to GPIO18. Data flows from the Pi into the matrix.
- **GND**: ground. Connect to a Pi GND pin (and to the external supply's GND).
- **DOUT**: data out. Connect to the DIN of a second matrix to chain them; leave open otherwise.

## Wiring
- **Step 1:** **5V** to a 5 V supply (and **GND** to its GND).
- **Step 2:** join that supply's GND to a Pi GND pin (a common ground).
- **Step 3:** **DIN** to GPIO18.
- **Step 4:** in the inspector set **rows** and **cols**.

```
GPIO18 -> DIN    5V -> 5V    GND -> GND
```

## Example code
```python
import board, neopixel
m = neopixel.NeoPixel(board.D18, 64, auto_write=False)   # GPIO18, 64 pixels (8x8), send only on show()
m[9] = (0, 80, 0)                                        # pixel 9 = dim green (red, green, blue 0..255)
m.show()                                                 # send the colours to the matrix
```
You should see one green pixel just below and to the right of the top-left corner.

## In Circuitville
Set **rows** (default 8) and **cols** (default 8) in the inspector, up to 16x16. Pixels run left to right, row by row. Colours show after `show()`. `DOUT` can chain to a second matrix. Wire `5V`, `GND` and `DIN` like the strip.

## Common mistakes
- **Nothing lights.** No common ground, or DIN is not on GPIO18.
- **Pixel appears in the wrong place.** The index is row × cols + col, counting from 0 at the top-left.
- **Wrong number of pixels in code.** The program's count must equal rows × cols.
- **Forgot `show()`.** With `auto_write=False`, nothing changes until `show()`.
- **Pi resets when many pixels are white** (real hardware): the supply is too weak. Use an external 5 V source.

## Safety and real-life notes
- Never power a full matrix from the Pi's 5 V pin. Use a supply rated for several amps and keep brightness low.
- Add a 1000 µF capacitor across the supply and a 300-500 Ω resistor on the data wire on a real project.
- Some real matrices are wired in a zig-zag, so odd rows run backwards. This one runs left to right on every row.

## Try next
- Light the first pixel of each row in a loop.
- Set `brightness=0.3` in the `NeoPixel(...)` call to save power.
- Draw a diagonal line (index = i × (cols + 1)).
- Turn the example into a rainbow, like the `neopixel` rainbow project.
