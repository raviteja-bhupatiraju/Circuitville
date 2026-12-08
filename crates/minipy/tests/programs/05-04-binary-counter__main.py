from gpiozero import LEDBoard
from time import sleep

bar = LEDBoard(5, 6, 13, 19, 26, 12, 16, 20, 21, 8)    # ten LEDs, left to right

for number in range(32):
    bits = [(number >> i) & 1 for i in range(10)]    # bit 0 is the rightmost LED
    bar.value = tuple(reversed(bits))                 # show it with bit 0 on the right
    print(number, bits)
    sleep(0.25)
