import RPi.GPIO as GPIO
import time

LED_PIN, SWITCH_PIN = 17, 2

GPIO.setmode(GPIO.BCM)
GPIO.setup(LED_PIN, GPIO.OUT)
GPIO.setup(SWITCH_PIN, GPIO.IN, pull_up_down=GPIO.PUD_UP)   # HIGH until the switch pulls it to GND

try:
    while True:
        if GPIO.input(SWITCH_PIN) == GPIO.LOW:      # LOW = switch closed
            GPIO.output(LED_PIN, GPIO.HIGH)
        else:
            GPIO.output(LED_PIN, GPIO.LOW)
        time.sleep(0.05)                            # look 20 times a second
finally:
    GPIO.cleanup()
