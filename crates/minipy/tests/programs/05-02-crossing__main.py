from gpiozero import LED, Button
from time import sleep

red, amber, green = LED(17), LED(27), LED(22)
button = Button(2)

green.on()                       # cars may go
while True:
    button.wait_for_press()      # sleep until a pedestrian presses
    print("Pedestrian waiting")
    sleep(1)
    green.off()
    amber.on()
    sleep(1.5)
    amber.off()
    red.on()
    print("Please cross")
    sleep(3)
    red.off()
    green.on()
