import smbus2
from gpiozero import Buzzer
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
buzzer = Buzzer(17)
last = None

def seconds():
    b = bus.read_byte_data(0x68, 0)               # register 0 = seconds, in BCD
    return (b >> 4) * 10 + (b & 0x0F)

while True:
    now = seconds()
    if now != last:                                # a new second has started
        last = now
        buzzer.on(); sleep(0.05); buzzer.off()
        print("Beep at second", now)
    sleep(0.05)
