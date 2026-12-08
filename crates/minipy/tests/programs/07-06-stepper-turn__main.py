import RPi.GPIO as GPIO
import time

PINS = (17, 18, 27, 22)                       # IN1 IN2 IN3 IN4
HALF_STEPS = [(1, 0, 0, 0), (1, 1, 0, 0), (0, 1, 0, 0), (0, 1, 1, 0),
              (0, 0, 1, 0), (0, 0, 1, 1), (0, 0, 0, 1), (1, 0, 0, 1)]

GPIO.setmode(GPIO.BCM)
for p in PINS:
    GPIO.setup(p, GPIO.OUT, initial=0)

def step(count):
    """Positive = clockwise, negative = anticlockwise."""
    order = HALF_STEPS if count > 0 else HALF_STEPS[::-1]
    for i in range(abs(count)):
        pattern = order[i % 8]
        for pin, level in zip(PINS, pattern):
            GPIO.output(pin, level)
        time.sleep(0.002)                      # the motor needs ~2 ms per step

try:
    step(512)         # 512 half-steps = 45 degrees (4096 = one full turn)
    print("clockwise done")
    time.sleep(0.5)
    step(-256)        # back 22.5 degrees
    print("anticlockwise done")
finally:
    for p in PINS:
        GPIO.output(p, 0)       # de-energise the coils so the motor stays cool
    GPIO.cleanup()
