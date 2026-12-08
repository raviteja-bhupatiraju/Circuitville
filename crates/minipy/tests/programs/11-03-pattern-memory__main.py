from gpiozero import LED, Button, Buzzer
from time import sleep

lights = [LED(17), LED(27), LED(22), LED(23)]
buttons = [Button(2), Button(3), Button(4), Button(10)]
buzzer = Buzzer(24)
PATTERN = [0, 2, 1]                           # the pattern to remember (try longer ones!)

def show(pattern):
    for i in pattern:
        lights[i].on(); sleep(0.4); lights[i].off(); sleep(0.2)

def read_player(count):
    entered = []
    while len(entered) < count:
        for i, b in enumerate(buttons):
            if b.is_pressed:
                entered.append(i)
                lights[i].on(); b.wait_for_release(); lights[i].off()
        sleep(0.02)
    return entered

print("Watch...")
show(PATTERN)
print("Your turn!")
if read_player(len(PATTERN)) == PATTERN:
    print("You win!")
    for _ in range(3):
        buzzer.on(); sleep(0.1); buzzer.off(); sleep(0.1)
else:
    print("Wrong pattern")
