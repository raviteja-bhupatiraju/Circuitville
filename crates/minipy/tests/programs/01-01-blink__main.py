from gpiozero import LED
from time import sleep

led = LED(17)          # an LED on GPIO pin 17

while True:
    led.on()           # pin HIGH: 3.3 V, the LED lights
    sleep(1)           # wait one second
    led.off()          # pin LOW: 0 V, the LED goes dark
    sleep(1)
