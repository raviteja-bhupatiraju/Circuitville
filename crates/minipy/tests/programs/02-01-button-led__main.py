from gpiozero import LED, Button
from signal import pause

led = LED(17)
button = Button(2)          # wired between GPIO2 and GND

button.when_pressed = led.on
button.when_released = led.off

pause()                     # keep the program running, waiting for events
