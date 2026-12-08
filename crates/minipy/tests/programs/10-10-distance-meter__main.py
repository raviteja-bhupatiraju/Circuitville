from gpiozero import DistanceSensor, LED
from time import sleep

sensor = DistanceSensor(echo=24, trigger=23, max_distance=2)     # metres
near = LED(17)

while True:
    cm = sensor.distance * 100
    print(f"{cm:.0f} cm")
    if cm < 20:
        near.on()
    else:
        near.off()
    sleep(0.3)
