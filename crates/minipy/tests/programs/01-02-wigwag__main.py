from gpiozero import LED
from time import sleep

red = LED(17)
blue = LED(27)

while True:
    red.on()
    blue.off()
    sleep(0.5)
    red.off()
    blue.on()
    sleep(0.5)
