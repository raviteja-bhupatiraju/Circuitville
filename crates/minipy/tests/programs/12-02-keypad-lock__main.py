from gpiozero import OutputDevice, DigitalInputDevice, LED
from time import sleep

rows = [OutputDevice(p) for p in (5, 6, 13, 19)]
cols = [DigitalInputDevice(p, pull_up=False) for p in (12, 16, 20, 21)]
KEYS = ["123A", "456B", "789C", "*0#D"]

def read_key():
    for r, row in enumerate(rows):
        row.on()                  # send current down this row...
        sleep(0.02)               # (give the signal a moment to settle)
        for c, col in enumerate(cols):
            if col.value:         # ...and see which column it comes back on
                row.off()
                return KEYS[r][c]
        row.off()
    return None


green, red = LED(17), LED(27)
SECRET = "1234"
typed = ""
last = None
print("Enter the code")

while True:
    key = read_key()
    if key and key != last:
        typed += key
        print("*" * len(typed))
        if len(typed) == len(SECRET):
            if typed == SECRET:
                print("Unlocked!")
                green.on(); sleep(2); green.off()
            else:
                print("Wrong code")
                red.blink(0.1, 0.1, n=3, background=False)
            typed = ""
    last = key
    sleep(0.05)
