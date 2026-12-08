import smbus2
from gpiozero import MotionSensor, Buzzer
from time import sleep

bus = smbus2.SMBus(1)        # I2C bus 1 = GPIO2 (SDA) and GPIO3 (SCL)
pir = MotionSensor(4)
buzzer = Buzzer(17)

while True:
    dark = bus.read_byte_data(0x48, 0x41) < 60       # the LDR divider on channel 1
    if dark and pir.motion_detected:                   # both conditions: `and`
        print("Intruder in the dark!")
        buzzer.beep(0.1, 0.1, n=5, background=False)
    sleep(0.2)
