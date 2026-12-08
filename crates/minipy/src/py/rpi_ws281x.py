import circuitville_hw

WS2811_STRIP_RGB = 0x00100800
WS2811_STRIP_GRB = 0x00081000


def Color(red, green, blue, white=0):
    return (white << 24) | (red << 16) | (green << 8) | blue


class PixelStrip:
    def __init__(self, num, pin, freq_hz=800000, dma=10, invert=False, brightness=255, channel=0, strip_type=None, gamma=None):
        self._n = num
        self._pin = pin
        self._brightness = brightness
        self._px = []
        for _ in range(num):
            self._px.append(0)

    def begin(self):
        pass

    def numPixels(self):
        return self._n

    def setPixelColor(self, n, color):
        self._px[n] = color

    def setPixelColorRGB(self, n, red, green, blue, white=0):
        self._px[n] = (red << 16) | (green << 8) | blue

    def getPixelColor(self, n):
        return self._px[n]

    def setBrightness(self, b):
        self._brightness = b

    def getBrightness(self):
        return self._brightness

    def show(self):
        out = []
        for c in self._px:
            out.append(((c >> 16) & 255) * self._brightness // 255)
            out.append(((c >> 8) & 255) * self._brightness // 255)
            out.append((c & 255) * self._brightness // 255)
        rows = []
        for i in range(self._n):
            rows.append((out[3 * i], out[3 * i + 1], out[3 * i + 2]))
        circuitville_hw.pixels(self._pin, rows)
