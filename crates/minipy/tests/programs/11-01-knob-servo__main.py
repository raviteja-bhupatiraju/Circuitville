import smbus2
from gpiozero import Servo
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
servo = Servo(18, min_pulse_width=0.5 / 1000, max_pulse_width=2.5 / 1000)

while True:
    value = bus.read_byte_data(0x48, 0x40)       # 0..255 from the knob
    servo.value = value / 255 * 2 - 1            # 0..255 -> -1..+1
    print("Angle", round(value / 255 * 180))
    sleep(0.1)
