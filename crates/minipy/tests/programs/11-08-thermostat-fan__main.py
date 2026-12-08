from w1thermsensor import W1ThermSensor
from gpiozero import DigitalOutputDevice
from time import sleep

sensor = W1ThermSensor()
fan = DigitalOutputDevice(17)            # drives the transistor that switches the motor
ON_ABOVE, OFF_BELOW = 28, 26             # two thresholds = hysteresis: no rapid on/off chatter

while True:
    t = sensor.get_temperature()
    if t > ON_ABOVE and not fan.value:
        fan.on(); print(f"{t:.1f} C: Fan on")
    elif t < OFF_BELOW and fan.value:
        fan.off(); print(f"{t:.1f} C: Fan off")
    sleep(0.5)
