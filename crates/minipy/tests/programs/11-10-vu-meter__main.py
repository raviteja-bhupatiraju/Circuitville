import smbus2
from gpiozero import OutputDevice
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
data, clock, latch = OutputDevice(17), OutputDevice(27), OutputDevice(22)

def shift_out(byte):
    for i in range(7, -1, -1):
        data.value = (byte >> i) & 1
        clock.on(); clock.off()
    latch.on(); latch.off()

while True:
    value = bus.read_byte_data(0x48, 0x40)         # knob: 0..255
    level = round(value / 255 * 8)                  # 0..8 LEDs
    shift_out((1 << level) - 1)                     # 3 -> 0b0111: the lowest 3 outputs on
    print("Level", level)
    sleep(0.3)
