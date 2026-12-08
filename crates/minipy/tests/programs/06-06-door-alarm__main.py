from gpiozero import Button, Buzzer
from signal import pause

door = Button(2)             # reed switch: closed while the magnet is near
buzzer = Buzzer(17)

door.when_released = buzzer.on      # magnet moved away -> door opened
door.when_pressed = buzzer.off      # magnet back -> door closed
print("Door alarm armed")
pause()
