"""Minimal driver for a 16x2 LCD with a PCF8574 I2C backpack (HD44780 in 4-bit mode)."""
import time

class LCD1602:
    BACKLIGHT, ENABLE, RS = 0x08, 0x04, 0x01

    def __init__(self, bus, address=0x27):
        self.bus, self.address = bus, address
        for nibble in (0x3, 0x3, 0x3, 0x2):          # the magic wake-up sequence: 3,3,3 then 2 = "switch to 4-bit mode"
            self._nibble(nibble, 0)
        self._send(0x28, 0)                           # 4-bit, 2 lines, 5x8 font
        self._send(0x0C, 0)                           # display on, cursor off
        self._send(0x06, 0)                           # cursor moves right after each character
        self.clear()

    def _nibble(self, nibble, rs):
        byte = (nibble << 4) | self.BACKLIGHT | rs
        self.bus.write_byte(self.address, byte | self.ENABLE)    # E high ...
        time.sleep(0.0005)
        self.bus.write_byte(self.address, byte & ~self.ENABLE)   # ... E low: the display latches the nibble
        time.sleep(0.0005)

    def _send(self, byte, rs):
        self._nibble(byte >> 4, rs)
        self._nibble(byte & 0x0F, rs)

    def clear(self):
        self._send(0x01, 0)
        time.sleep(0.002)

    def print(self, text, line=0, col=0):
        self._send(0x80 | (0x40 if line else 0x00) | col, 0)     # move the cursor
        for ch in str(text)[:16 - col]:
            self._send(ord(ch) if ord(ch) < 128 else 0xDF, self.RS)
