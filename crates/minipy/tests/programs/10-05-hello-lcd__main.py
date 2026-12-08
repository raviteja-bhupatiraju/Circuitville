import smbus2
from lcd import LCD1602          # the driver in lcd.py (open it to see how it talks to the chip)

lcd = LCD1602(smbus2.SMBus(1), 0x27)
lcd.print("Hi Circuitville!", line=0)
lcd.print("I2C is fun :)", line=1)
print("Text sent")
