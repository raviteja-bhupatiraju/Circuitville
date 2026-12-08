from gpiozero import RotaryEncoder, Button
from signal import pause

encoder = RotaryEncoder(17, 27, max_steps=100)     # CLK and DT
push = Button(22)

def show():
    print("Count", encoder.steps)

encoder.when_rotated = show
push.when_pressed = lambda: (setattr(encoder, "steps", 0), print("Reset"))
print("Turn the knob")
pause()
