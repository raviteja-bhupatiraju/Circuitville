from gpiozero import RGBLED
from time import sleep

led = RGBLED(red=17, green=27, blue=22, pwm=False)    # on/off only: 8 colours

colours = {
    "red": (1, 0, 0), "green": (0, 1, 0), "blue": (0, 0, 1),
    "yellow": (1, 1, 0), "cyan": (0, 1, 1), "magenta": (1, 0, 1), "white": (1, 1, 1),
}

while True:
    for name, rgb in colours.items():
        print(name)
        led.color = rgb          # (red, green, blue), each 0 or 1
        sleep(1)
