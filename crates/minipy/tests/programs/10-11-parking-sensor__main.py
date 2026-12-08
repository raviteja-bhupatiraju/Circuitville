from gpiozero import DistanceSensor, Buzzer
from time import sleep

sensor = DistanceSensor(echo=24, trigger=23, max_distance=2)
buzzer = Buzzer(17)

while True:
    cm = sensor.distance * 100
    if cm > 100:
        buzzer.off()
        sleep(0.2)
    else:
        buzzer.on()
        sleep(0.03)
        buzzer.off()
        sleep(0.02 + cm / 100 * 0.5)       # closer = shorter pause = faster beeps
        print(f"{cm:.0f} cm")
