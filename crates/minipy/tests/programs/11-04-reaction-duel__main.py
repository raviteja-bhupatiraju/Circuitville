import random
from time import sleep
from gpiozero import LED, Button

go = LED(17)
p1, p2 = Button(2), Button(3)

print("Get ready...")
sleep(random.uniform(1.5, 3))
go.on()
winner = None
while winner is None:
    if p1.is_pressed:
        winner = 1
    elif p2.is_pressed:
        winner = 2
    sleep(0.005)
go.off()
print(f"Player {winner} wins!")
