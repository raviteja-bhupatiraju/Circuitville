from gpiozero import RotaryEncoder, PWMLED
from signal import pause

encoder = RotaryEncoder(17, 27, max_steps=10)
led = PWMLED(24)

def changed():
    led.value = (encoder.steps + 10) / 20           # -10..10  ->  0..1
    print("Brightness", round(led.value * 100), "%")

encoder.when_rotated = changed
print("Turn to dim")
pause()
