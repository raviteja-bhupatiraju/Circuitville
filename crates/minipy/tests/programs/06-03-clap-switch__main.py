from gpiozero import DigitalInputDevice, LED
from signal import pause

mic = DigitalInputDevice(17, bounce_time=0.3)    # ignore echoes for 0.3 s
led = LED(27)

mic.when_activated = led.toggle
print("Clap to toggle the light")
pause()
