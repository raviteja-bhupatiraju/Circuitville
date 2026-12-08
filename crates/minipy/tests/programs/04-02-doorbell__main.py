from gpiozero import Buzzer, Button
from signal import pause

buzzer = Buzzer(17)
button = Button(2)

button.when_pressed = buzzer.on
button.when_released = buzzer.off

pause()
