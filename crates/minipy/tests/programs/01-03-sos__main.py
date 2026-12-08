from gpiozero import LED
from time import sleep

led = LED(17)
DOT = 0.2     # seconds

def flash(length):
    led.on()
    sleep(length)
    led.off()
    sleep(DOT)              # gap between flashes

def letter_s():
    for _ in range(3):
        flash(DOT)

def letter_o():
    for _ in range(3):
        flash(DOT * 3)

while True:
    letter_s()
    letter_o()
    letter_s()
    print("SOS")
    sleep(DOT * 7)          # long pause between words
