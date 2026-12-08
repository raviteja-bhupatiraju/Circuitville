from gpiozero import LEDBoard, Button, Buzzer
from time import sleep

display = LEDBoard(17, 18, 27, 22, 23, 24, 25)
start = Button(2)
buzzer = Buzzer(26)
DIGITS = {0: "abcdef", 1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg", 5: "acdfg", 6: "acdefg", 7: "abc", 8: "abcdefg", 9: "abcdfg"}

def show(n):
    display.value = tuple(1 if s in DIGITS[n] else 0 for s in "abcdefg")

show(9)
print("Press the button to start")
start.wait_for_press()
for n in range(9, -1, -1):
    show(n)
    print(n)
    sleep(0.5)
for _ in range(3):
    buzzer.on(); sleep(0.2); buzzer.off(); sleep(0.1)
print("Time's up!")
