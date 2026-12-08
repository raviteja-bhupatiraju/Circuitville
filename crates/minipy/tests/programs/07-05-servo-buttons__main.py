from gpiozero import Servo, Button
from signal import pause

servo = Servo(17, min_pulse_width=0.5 / 1000, max_pulse_width=2.5 / 1000)
left, right = Button(2), Button(3)
servo.mid()
value = 0.0                              # -1 .. +1

def nudge(step):
    global value
    value = max(-1.0, min(1.0, value + step))
    servo.value = value
    print("Angle about", round((value + 1) * 90), "degrees")

left.when_pressed = lambda: nudge(-0.25)
right.when_pressed = lambda: nudge(+0.25)
pause()
