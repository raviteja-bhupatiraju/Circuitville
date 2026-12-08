from gpiozero import OutputDevice, DigitalInputDevice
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

last = None
while True:
    key = read_key()
    if key and key != last:
        print("Key", key)
    last = key
    sleep(0.05)
