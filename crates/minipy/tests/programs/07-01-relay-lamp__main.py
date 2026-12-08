from gpiozero import OutputDevice
from time import sleep

relay = OutputDevice(17, active_high=True, initial_value=False)

while True:
    relay.on()          # coil energised: COM connects to NO, the lamp lights
    sleep(2)
    relay.off()
    sleep(2)
