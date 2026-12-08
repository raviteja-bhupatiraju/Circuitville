import smbus2
import struct, math
from gpiozero import LED
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
IMU = 0x68
left, right = LED(17), LED(27)
bus.write_byte_data(IMU, 0x6B, 0)                    # the chip starts asleep: write 0 to PWR_MGMT_1 to wake it

def tilt_degrees():
    raw = bus.read_i2c_block_data(IMU, 0x3B, 6)       # ax, ay, az, each 16 bits (big-endian)
    ax, ay, az = struct.unpack(">hhh", bytes(raw))
    return math.degrees(math.atan2(-ax, az))          # tilt around the Y axis

while True:
    angle = tilt_degrees()
    left.value = angle > 15
    right.value = angle < -15
    print(f"Tilt: {angle:.0f} degrees")
    sleep(0.2)
