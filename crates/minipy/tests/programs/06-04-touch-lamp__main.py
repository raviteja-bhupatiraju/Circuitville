from gpiozero import Button, LED
from signal import pause

pad = Button(17, pull_up=False)     # the module drives OUT HIGH when touched
led = LED(27)

pad.when_pressed = led.toggle
pause()
