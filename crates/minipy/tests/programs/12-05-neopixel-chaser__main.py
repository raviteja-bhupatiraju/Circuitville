from rpi_ws281x import PixelStrip, Color
from time import sleep

COUNT = 8
strip = PixelStrip(COUNT, 18)       # 8 pixels, data on GPIO18
strip.begin()

while True:
    for i in range(COUNT):
        for j in range(COUNT):
            strip.setPixelColor(j, Color(255, 0, 0) if j == i else Color(0, 0, 0))
        strip.show()                # nothing changes until show()!
        print("Pixel", i)
        sleep(0.15)
