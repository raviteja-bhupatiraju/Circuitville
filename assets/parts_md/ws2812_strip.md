# WS2812 LED strip (NeoPixel)

**What it is.** A strip of RGB LEDs, each with a tiny chip inside. You send **one stream of colours** down a single data wire (DIN); each chip keeps its colour and passes the rest on. Think of a line of people passing a message down the row: each takes its own part and hands on the rest. See `concepts/neopixel`.

**What it's for.** Mood lighting, a rainbow, a progress bar, a status indicator, an LED clock, a sound-reactive light, holiday decorations.

## How it works
Each LED has red, green and blue elements (mix them for any colour) and a small controller chip. The first chip reads the first 24 bits (8 each for red, green and blue) from the data stream, keeps them, and sends the rest on to the next chip. After the data stops for a moment, all chips show their colours together. That is why nothing changes until you call `show()`.

Power: each LED draws up to about **60 mA at full white**. Worked example: 8 LEDs x 60 mA = 480 mA. Thirty LEDs would need 1.8 A, more than the Pi's 5V pin should supply: use a separate 5 V supply.

## Pins and legs
- **5V**: the power for all LEDs. Connect to the **5V pin** (or an external 5 V supply).
- **DIN (data)**: the colour data comes in here, from GPIO18. Data flows from the Pi into the strip.
- **GND**: ground. Share it with the Pi.

## Wiring
- **Step 1:** 5V to the 5V pin.
- **Step 2:** GND to a GND pin. The grounds must be shared.
- **Step 3:** DIN to GPIO18.

`GPIO18 -> DIN ... 5V -> 5V ... GND -> GND`

## Example code
```python
from rpi_ws281x import PixelStrip, Color

strip = PixelStrip(8, 18)            # 8 LEDs on GPIO18
strip.begin()                        # start the strip
strip.setPixelColor(0, Color(255, 0, 0))   # first LED: full red
strip.show()                         # nothing changes until show()!
```
Or with the Adafruit library: `import board, neopixel; pixels = neopixel.NeoPixel(board.D18, 8)`.

A rainbow that moves along the strip:

```python
import board, neopixel
from colorsys import hsv_to_rgb
from time import sleep

COUNT = 8
pixels = neopixel.NeoPixel(board.D18, COUNT, brightness=0.3, auto_write=False)

def wheel(position):
    r, g, b = hsv_to_rgb(position % 1.0, 1.0, 1.0)      # hue goes round a colour wheel
    return int(r * 255), int(g * 255), int(b * 255)

offset = 0.0
while True:
    for i in range(COUNT):
        pixels[i] = wheel(i / COUNT + offset)    # each LED gets a shifted colour
    pixels.show()                                # send it all to the strip
    offset += 0.05
    sleep(0.1)
```

## In Circuitville
The number of LEDs is the `count` parameter (default 8). Wire 5V, GND and DIN; Circuitville shows "needs 5 V + GND" until power is connected.

## Common mistakes
- **Forgetting `show()`.** The colours are stored but not sent.
- **No 5 V or no common ground.** Circuitville shows "needs 5 V + GND".
- **DIN and DOUT swapped** on a real strip: data flows one way only. Connect to the DIN end.
- **Too bright and too much current.** Lower the brightness (`brightness=0.3`).
- **Wrong pin.** Use GPIO18 as in the examples.

## Safety and real-life notes
A real strip needs 5 V data. A 3.3 V GPIO signal usually works for short wires, but a level shifter is safer. Add a 330-470 Ω resistor in series with DIN and a 1000 µF capacitor across the 5 V supply to protect the first LED. Never look straight at full-white LEDs.

## Try next
- Light the first LED red, the second green and the third blue.
- Make a single light that runs along the strip.
- Use the rainbow code, then change `brightness`.
- Show a progress bar: light more LEDs as a potentiometer value grows.

## Key words
- **RGB**: red, green, blue; mix them for any colour.
- **DIN**: data in, where the colour stream enters.
- **Pixel**: one LED on the strip.
