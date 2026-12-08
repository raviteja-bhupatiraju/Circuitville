import smbus2
from gpiozero import DigitalInputDevice
from signal import pause
from lcd import LCD1602

lcd = LCD1602(smbus2.SMBus(1), 0x27)
mic = DigitalInputDevice(17, bounce_time=0.3)
claps = 0

def clapped():
    global claps
    claps += 1
    lcd.print(f"Claps: {claps}      ", line=0)
    print(f"Claps: {claps}")

lcd.print("Clap!", line=0)
mic.when_activated = clapped
pause()
