import smbus2
from gpiozero import PWMLED
from time import sleep

bus = smbus2.SMBus(1)            # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
ADC = 0x48                       # PCF8591 address
led = PWMLED(17)

while True:
    value = bus.read_byte_data(ADC, 0x40 | 0)      # 0x40 = "read", | channel number
    led.value = value / 255                        # 0..255 -> 0..1
    print("knob", round(value / 255 * 100), "%")
    sleep(0.2)
