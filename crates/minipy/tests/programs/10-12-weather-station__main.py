import csv, time, smbus2
from w1thermsensor import W1ThermSensor
from lcd import LCD1602

bus = smbus2.SMBus(1)
lcd = LCD1602(bus, 0x27)
thermometer = W1ThermSensor()

with open("weather.csv", "a", newline="") as f:
    log = csv.writer(f)
    for sample in range(6):
        celsius = thermometer.get_temperature()
        light = round(bus.read_byte_data(0x48, 0x41) / 255 * 100)       # LDR divider on channel 1
        lcd.print(f"Temp {celsius:5.1f} C   ", line=0)
        lcd.print(f"Light {light:3d} %    ", line=1)
        log.writerow([sample, round(celsius, 1), light])
        f.flush()
        print(f"Logged {celsius:.1f} C, light {light}%")
        time.sleep(1)
print("Done")
