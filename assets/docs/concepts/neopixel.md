# NeoPixels (WS2812 strips)
A WS2812 pixel is a red, green and blue LED with a tiny chip. Pixels are chained: the Pi sends one stream of 24-bit colours down the data wire and each chip keeps the first colour it sees and passes the rest on. Two Python libraries are common: `rpi_ws281x` (`PixelStrip`) and Adafruit's `neopixel` with `board.D18`.
- Pixels are set in memory first; **`show()`** sends them.
- Power: about 60 mA per pixel at full white. Real strips need a 5 V supply of their own with grounds joined.
- Use low `brightness` for comfortable light and a safe supply.
