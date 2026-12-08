from gpiozero import LEDBoard
from time import sleep

bar = LEDBoard(5, 6, 13, 19, 26, 12, 16, 20, 21, 8)    # ten LEDs, left to right

position = 0
direction = 1                       # +1 moving right, -1 moving left

while True:
    bar.off()
    bar[position].on()              # light just one LED
    sleep(0.06)
    position += direction
    if position in (0, 9):          # reached an end: turn round
        direction = -direction
