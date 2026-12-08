import random
from gpiozero import LEDBoard, Button
from time import sleep

display = LEDBoard(17, 18, 27, 22, 23, 24, 25)
button = Button(2)
DIGITS = {            # which segments (a..g) are on for each digit
    0: "abcdef", 1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg",
    5: "acdfg", 6: "acdefg", 7: "abc", 8: "abcdefg", 9: "abcdfg",
}

def show(n):
    display.value = tuple(1 if s in DIGITS[n] else 0 for s in "abcdefg")

show(0)
while True:
    button.wait_for_press()
    for _ in range(8):                      # rolling animation
        show(random.randint(1, 6))
        sleep(0.08)
    result = random.randint(1, 6)
    show(result)
    print("Rolled", result)
    button.wait_for_release()
