import smbus2
from gpiozero import LED
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
led = LED(17)
DARK = 60                         # below this reading (0..255) it is "dark"

while True:
    light = bus.read_byte_data(0x48, 0x40 | 1)     # channel 1: the LDR divider
    if light < DARK:
        led.on()
    else:
        led.off()
    print("light", light)
    sleep(0.3)
