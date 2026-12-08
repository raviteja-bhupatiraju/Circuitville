import smbus2
import math
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
ADC = 0x4B                       # ADS7830, channel 0 -> command 0x84
R_FIXED, R0, T0, BETA = 10000, 10000, 298.15, 3950

def read_celsius():
    value = bus.read_byte_data(ADC, 0x84)           # 0..255
    volts = max(value, 1) / 255 * 3.3
    r_therm = R_FIXED * volts / (3.3 - volts)       # from the voltage divider
    kelvin = 1 / (1 / T0 + math.log(r_therm / R0) / BETA)
    return kelvin - 273.15

while True:
    t = read_celsius()
    print(f"Temperature: {t:.1f} C")
    if t > 35:
        print("HOT!")
    sleep(0.5)
