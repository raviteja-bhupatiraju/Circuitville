from gpiozero import LED, Button
from signal import pause

led = LED(17)
button = Button(2, bounce_time=0.05)
presses = 0                      # a variable that remembers

def counted():
    global presses               # we want to change the variable outside the function
    presses += 1
    print("Pressed", presses, "times")
    led.blink(on_time=0.1, n=1, background=True)

button.when_pressed = counted
pause()
