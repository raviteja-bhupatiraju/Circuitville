from gpiozero import LED
from time import sleep

red, amber, green = LED(17), LED(27), LED(22)

while True:
    red.on()
    sleep(3)            # stop
    red.off()
    green.on()
    sleep(3)            # go
    green.off()
    amber.on()
    sleep(1)            # get ready
    amber.off()
