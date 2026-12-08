from gpiozero import LED
from time import sleep

led = LED(17)
led.blink(on_time=0.1, off_time=0.9)    # runs in a background thread

count = 0
while True:
    count += 1
    print("Main program is free to work: tick", count)
    sleep(2)
