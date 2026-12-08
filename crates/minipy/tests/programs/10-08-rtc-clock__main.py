import smbus2
from time import sleep
from lcd import LCD1602

bus = smbus2.SMBus(1)
lcd = LCD1602(bus, 0x27)

def bcd(b):                                  # 0x59 means 59: one decimal digit per 4 bits
    return (b >> 4) * 10 + (b & 0x0F)

while True:
    sec, minute, hour = (bcd(x) for x in bus.read_i2c_block_data(0x68, 0, 3))
    text = f"{hour:02d}:{minute:02d}:{sec:02d}"
    lcd.print("Clock (UTC)", line=0)
    lcd.print(text, line=1)
    print(text)
    sleep(1)
