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
        pixels[i] = wheel(i / COUNT + offset)
    pixels.show()
    offset += 0.05
    print("Frame", round(offset, 2))
    sleep(0.1)
