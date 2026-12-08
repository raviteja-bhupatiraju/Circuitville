from gpiozero import LED, Button
from signal import pause

led = LED(17)
button = Button(2, bounce_time=0.05)    # ignore contact bounce shorter than 50 ms

button.when_pressed = led.toggle        # on -> off -> on ...

pause()
