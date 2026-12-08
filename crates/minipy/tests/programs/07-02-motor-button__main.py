from gpiozero import DigitalOutputDevice, Button
from signal import pause

motor = DigitalOutputDevice(17)      # drives the transistor's base
button = Button(2)

button.when_pressed = motor.on
button.when_released = motor.off
pause()
