import smbus2
from time import sleep
from lcd import LCD1602

bus = smbus2.SMBus(1)
lcd = LCD1602(bus, 0x27)

while True:
    value = bus.read_byte_data(0x48, 0x40)            # knob on channel 0
    percent = round(value / 255 * 100)
    lcd.print(f"Knob: {percent:3d}%   ", line=0)
    lcd.print("#" * round(value / 255 * 16) + " " * 16, line=1)   # a bar up to 16 characters
    print("Knob", percent)
    sleep(0.3)
