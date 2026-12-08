import circuitville_hw

RGB = "RGB"
GRB = "GRB"
RGBW = "RGBW"
GRBW = "GRBW"


def _rgb(c):
    if isinstance(c, int):
        return ((c >> 16) & 255, (c >> 8) & 255, c & 255)
    return (c[0], c[1], c[2])


class NeoPixel:
    def __init__(self, pin, n, brightness=1.0, auto_write=True, pixel_order=None, bpp=3):
        self.pin = pin
        self.n = n
        self.brightness = brightness
        self.auto_write = auto_write
        self._px = []
        for _ in range(n):
            self._px.append((0, 0, 0))
        if auto_write:
            self.show()

    def __len__(self):
        return self.n

    def __getitem__(self, i):
        return self._px[i]

    def __setitem__(self, i, c):
        self._px[i] = _rgb(c)
        if self.auto_write:
            self.show()

    def fill(self, c):
        c = _rgb(c)
        for i in range(self.n):
            self._px[i] = c
        if self.auto_write:
            self.show()

    def show(self):
        out = []
        for p in self._px:
            out.append((int(p[0] * self.brightness), int(p[1] * self.brightness), int(p[2] * self.brightness)))
        circuitville_hw.pixels(self.pin, out)

    def deinit(self):
        self.fill((0, 0, 0))
