from gpiozero import PWMOutputDevice
from time import sleep

motor = PWMOutputDevice(17)       # PWM into the transistor base

while True:
    for speed in (0.25, 0.5, 0.75, 1.0, 0.5, 0.0):
        print("Speed", speed)
        motor.value = speed       # duty cycle = average power
        sleep(1.5)
