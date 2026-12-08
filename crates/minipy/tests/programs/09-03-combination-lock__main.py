from gpiozero import Servo, Button, LED
from signal import pause
from time import sleep

servo = Servo(17, min_pulse_width=0.5 / 1000, max_pulse_width=2.5 / 1000)
buttons = [Button(2), Button(3), Button(4)]
green, red = LED(22), LED(27)

SECRET = [1, 2, 3]
entered = []
servo.min()                                   # locked

def press(number):
    entered.append(number)
    print("Entered", entered)
    if len(entered) == len(SECRET):
        if entered == SECRET:
            print("UNLOCKED")
            green.on()
            servo.max()                       # latch opens
            sleep(3)
            servo.min()
            green.off()
        else:
            print("Wrong code")
            red.blink(0.1, 0.1, n=3, background=False)
        entered.clear()

for i, b in enumerate(buttons, start=1):
    b.when_pressed = lambda n=i: press(n)     # n=i remembers each button's number

pause()
