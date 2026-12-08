# NeoPixel ring

**What it is.** A circle of **WS2812** RGB LEDs on one data wire, like a ring of tiny disco lights. Each LED ("pixel") has its own little chip inside, so you can give every pixel its own colour. Pixel 0 is at the top. The driver code is the same as for a strip (`concepts/neopixel`).

**What it's for.**
- Clocks and spinners, where a light travels around the circle.
- Mood lamps, status rings and colour wheels.
- Animations: rainbow, chase, breathing.

## How it works
The Pi sends a stream of numbers down the single **DIN** (data in) wire: 3 bytes (green, red, blue) per pixel. The first pixel keeps its 3 bytes and passes the rest on through its **DOUT** (data out) pin to the next pixel, and so on around the ring. After a short pause, all pixels show their new colours at once. That is why a long chain still needs just one data pin.

Power: each pixel can draw about 60 mA at full white. Worked example for a 16-pixel ring at full white: 16 × 60 mA ≈ **960 mA**, close to a full amp. A Pi 5 V pin is not meant for that, so a big ring needs its own 5 V supply. At lower brightness (for example 30 %) it needs about a third of that.

## Pins and legs
- **5V**: power in. Connect to 5 V.
- **DIN (data)**: data in. Connect to GPIO18. Data flows from the Pi into this pin.
- **GND**: ground. Connect to a Pi GND pin (and to the external supply's GND if you use one).
- **DOUT**: data out. Connect to the DIN of a second ring or strip to chain them. Leave it unconnected if you have only one.

## Wiring
- **Step 1:** ring **5V** to the 5 V pin (small ring) or to an external 5 V supply (big ring).
- **Step 2:** ring **GND** to Pi GND. If you use an external supply, its GND must also connect to Pi GND (common ground).
- **Step 3:** ring **DIN** to GPIO18.
- **Step 4:** set **count** (1-24) in the inspector to the number of pixels.

```
GPIO18 -> DIN    5V -> 5V    GND -> GND
```

## Example code
```python
import board, neopixel
ring = neopixel.NeoPixel(board.D18, 16, auto_write=False)   # GPIO18, 16 pixels, do not send until show()
ring[0] = (255, 0, 0)    # pixel 0 (top) = red (red, green, blue each 0..255)
ring.show()              # send the colours to the ring
```
You should see the top pixel glow red and the others stay dark.

## In Circuitville
Set **count** (1-24, default 16) in the inspector. Pixel 0 is at the top of the circle. The ring shows the colours you send with `show()`. `DOUT` can chain to another ring or strip.

## Common mistakes
- **Nothing lights.** No common ground between the Pi and the ring, or wrong data pin. Check GPIO18.
- **Wrong colours.** Some chips want GRB order; mixed-up colours mean the colour order is different.
- **Only the first few pixels work.** `count` in the inspector or the program is smaller than the real ring.
- **Flicker or odd colours on real hardware.** The data line is 3.3 V but the ring runs on 5 V; a level shifter may help.
- **Forgot `show()`.** With `auto_write=False`, nothing changes until you call it.

## Safety and real-life notes
- Each pixel can draw about 60 mA at full white. Power a big ring from a separate 5 V supply, not the Pi. Join the grounds.
- Add a 300-500 Ω resistor on the data line and a 1000 µF capacitor across the supply on a real project.
- Never connect or disconnect the data wire while the power is on.

## Try next
- Light every pixel in turn to make a spinner.
- Set all pixels to a dim green by setting each with a loop.
- Use `brightness=0.3` in `NeoPixel(...)` to lower the power draw.
- Make a rainbow that rotates around the ring.
