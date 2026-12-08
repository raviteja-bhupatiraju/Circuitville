from gpiozero import DistanceSensor, Servo
from time import sleep

sensor = DistanceSensor(echo=24, trigger=23, max_distance=2)
gate = Servo(18, min_pulse_width=0.5 / 1000, max_pulse_width=2.5 / 1000)
gate.min()                                  # closed
is_open = False

while True:
    car_near = sensor.distance < 0.3        # closer than 30 cm
    if car_near and not is_open:
        gate.max(); is_open = True; print("Gate open")
    elif not car_near and is_open:
        sleep(1)                            # keep it open a moment after the car leaves
        gate.min(); is_open = False; print("Gate closed")
    sleep(0.2)
