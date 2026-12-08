from gpiozero import LEDBoard, Button
from signal import pause

bar = LEDBoard(5, 6, 13, 19, 26, 12, 16, 20, 21, 8)    # ten LEDs, left to right
up, down = Button(2), Button(3)
level = 0

def show():
    bar.value = tuple(1 if i < level else 0 for i in range(10))     # first `level` LEDs on
    print("Level", level)

def louder():
    global level
    level = min(10, level + 1)
    show()

def quieter():
    global level
    level = max(0, level - 1)
    show()

up.when_pressed = louder
down.when_pressed = quieter
pause()
