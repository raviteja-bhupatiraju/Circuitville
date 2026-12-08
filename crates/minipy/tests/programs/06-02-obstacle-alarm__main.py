from gpiozero import DigitalInputDevice, LED
from time import sleep

sensor = DigitalInputDevice(17)       # reads the module's OUT pin
warning = LED(27)

while True:
    if sensor.value == 0:             # this module pulls OUT LOW when it sees something
        warning.on()
    else:
        warning.off()
    sleep(0.1)
