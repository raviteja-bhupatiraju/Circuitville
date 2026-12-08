import random
from time import sleep, monotonic
from gpiozero import LED, Button

led = LED(17)
button = Button(2)

print("Get ready...")
while True:
    led.off()
    sleep(random.uniform(2, 5))            # unpredictable wait
    start = monotonic()
    led.on()
    button.wait_for_press()
    reaction = (monotonic() - start) * 1000
    led.off()
    print(f"Reaction time: {reaction:.0f} ms")
    button.wait_for_release()
    sleep(1)
