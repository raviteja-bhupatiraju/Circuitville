from gpiozero import LEDBoard
from time import sleep

display = LEDBoard(17, 18, 27, 22, 23, 24, 25)      # segments a b c d e f g
DIGITS = {            # which segments (a..g) are on for each digit
    0: "abcdef", 1: "bc", 2: "abdeg", 3: "abcdg", 4: "bcfg",
    5: "acdfg", 6: "acdefg", 7: "abc", 8: "abcdefg", 9: "abcdfg",
}

def show(n):
    display.value = tuple(1 if s in DIGITS[n] else 0 for s in "abcdefg")

while True:
    for n in range(10):
        show(n)
        print(n)
        sleep(0.5)
