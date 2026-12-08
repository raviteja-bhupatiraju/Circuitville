import smbus2
from gpiozero import Servo
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
servo = Servo(18, min_pulse_width=0.5 / 1000, max_pulse_width=2.5 / 1000)
angle = 90                                          # start in the middle

while True:
    a = bus.read_byte_data(0x48, 0x41)              # left sensor  (channel 1)
    b = bus.read_byte_data(0x48, 0x42)              # right sensor (channel 2)
    if a > b + 10:
        angle = min(180, angle + 5)                 # turn towards the brighter side
    elif b > a + 10:
        angle = max(0, angle - 5)
    servo.value = angle / 90 - 1                    # 0..180 -> -1..+1
    print("Angle", angle)
    sleep(0.1)
