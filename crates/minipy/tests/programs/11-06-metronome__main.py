from gpiozero import Servo, Buzzer, Button
from time import sleep

servo = Servo(17, min_pulse_width=0.5 / 1000, max_pulse_width=2.5 / 1000)
tick = Buzzer(27)
faster, slower = Button(2), Button(3)
bpm = 60

def change(step):
    global bpm
    bpm = max(30, min(180, bpm + step))
    print("Tempo", bpm, "BPM")

faster.when_pressed = lambda: change(+30)
slower.when_pressed = lambda: change(-30)

side = -1
while True:
    side = -side                              # swing to the other side on every beat
    servo.value = side * 0.6
    tick.on(); sleep(0.03); tick.off()
    sleep(60 / bpm - 0.03)                    # time per beat = 60 seconds / beats per minute
