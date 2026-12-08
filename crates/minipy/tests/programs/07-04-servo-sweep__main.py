from gpiozero import Servo
from time import sleep

# 0.5 ms .. 2.5 ms pulses = the SG90's full 180 degrees (gpiozero's default 1..2 ms is only ~90)
servo = Servo(17, min_pulse_width=0.5 / 1000, max_pulse_width=2.5 / 1000)

while True:
    servo.min()          # 0 degrees
    sleep(1)
    servo.mid()          # 90 degrees
    sleep(1)
    servo.max()          # 180 degrees
    sleep(1)
