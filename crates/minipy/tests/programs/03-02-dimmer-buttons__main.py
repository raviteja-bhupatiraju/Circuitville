from gpiozero import PWMLED, Button
from signal import pause

led = PWMLED(17)
up, down = Button(2), Button(3)
level = 0.0                       # brightness 0..1

def change(step):
    global level
    level = min(1.0, max(0.0, level + step))     # keep it between 0 and 1
    led.value = level
    print("Brightness", round(level, 1))

up.when_pressed = lambda: change(+0.2)
down.when_pressed = lambda: change(-0.2)
pause()
