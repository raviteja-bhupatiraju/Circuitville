from gpiozero import LED, Button
from signal import pause

red, green = LED(17), LED(27)
b1, b2 = Button(2), Button(3)

b1.when_pressed = red.on
b1.when_released = red.off
b2.when_pressed = green.on
b2.when_released = green.off

pause()
