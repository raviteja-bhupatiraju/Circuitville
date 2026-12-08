import colorsys
from gpiozero import RGBLED
from time import sleep

led = RGBLED(17, 27, 22, pwm=True)    # pwm=True: every channel can be dimmed
hue = 0.0                              # position on the colour wheel, 0..1

while True:
    led.color = colorsys.hsv_to_rgb(hue, 1, 1)    # full saturation, full brightness
    hue = (hue + 0.01) % 1.0                      # move round the wheel, wrap at 1
    sleep(0.05)
