import RPi.GPIO as GPIO
import time

DATA, CLOCK, LATCH = 17, 27, 22       # DS, SHCP, STCP

GPIO.setmode(GPIO.BCM)
for pin in (DATA, CLOCK, LATCH):
    GPIO.setup(pin, GPIO.OUT, initial=0)

def shift_out(byte):
    """Send 8 bits (most significant first), then latch them to the outputs."""
    for i in range(7, -1, -1):
        GPIO.output(DATA, (byte >> i) & 1)    # put the bit on the data line
        GPIO.output(CLOCK, 1)                 # rising edge: the chip takes the bit in
        GPIO.output(CLOCK, 0)
    GPIO.output(LATCH, 1)                     # rising edge: show the 8 bits on Q0..Q7
    GPIO.output(LATCH, 0)

try:
    while True:
        for i in range(8):
            shift_out(1 << i)                 # one LED on: 1, 2, 4, 8 ...
            time.sleep(0.1)
finally:
    GPIO.cleanup()
