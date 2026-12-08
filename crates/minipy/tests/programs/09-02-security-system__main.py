from gpiozero import MotionSensor, LED, Buzzer, Button
from time import sleep

pir = MotionSensor(4)
arm_switch = Button(2)           # a switch: closed = armed
status = LED(17)                 # green: armed
alert = LED(27)                  # red: intruder
siren = Buzzer(22)

print("Disarmed")
while True:
    if arm_switch.is_pressed:
        status.on()
        if pir.motion_detected:
            print("INTRUDER!")
            alert.blink(0.1, 0.1)
            siren.beep(0.2, 0.2)
        else:
            alert.off()
            siren.off()
    else:
        status.off()
        alert.off()
        siren.off()
    sleep(0.1)
