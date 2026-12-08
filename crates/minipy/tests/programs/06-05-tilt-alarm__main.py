from gpiozero import Button, LED, Buzzer
from signal import pause

tilt = Button(2)
led = LED(17)
buzzer = Buzzer(27)

def alarm():
    print("Tilted!")
    led.blink(0.1, 0.1)
    buzzer.beep(0.1, 0.1)

def calm():
    led.off()
    buzzer.off()

tilt.when_pressed = alarm       # the ball closes the switch
tilt.when_released = calm
pause()
